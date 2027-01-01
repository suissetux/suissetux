// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Aufrufe von `kdialog` (Stand 25.12). Optionen, Ausgaben und Rückgabewerte wie im Original; was hier fehlt, geht unverändert an das Original.
use crate::{dialog::{Ausgabe, Dialog, Listenart, Liste, Plan, Teil, Wahl, Zeile, zahl}, feld::Feld, fortschritt, text::{kd_auf, ohne_kuerzel, qt}, texte::t};
use std::collections::{HashMap, HashSet};
use zeroize::Zeroizing;
const MIT: &[&str] = &["yesno", "yesnocancel", "warningyesno", "warningcontinuecancel", "warningyesnocancel", "sorry", "detailedsorry", "error", "detailederror", "msgbox", "inputbox", "password", "newpassword", "textbox", "combobox", "menu", "checklist", "radiolist", "progressbar", "ok-label", "yes-label", "no-label", "cancel-label", "continue-label", "icon", "title", "default", "attach", "embed", "geometry"];
const OHNE: &[&str] = &["separate-output", "slider"];
#[derive(Default, Debug)] struct Aufruf { mit: HashMap<&'static str, String>, ohne: HashSet<&'static str>, frei: Vec<String> }
fn lesen(a: &[String]) -> Option<Aufruf> {
    let mut r = Aufruf::default(); let mut i = a.iter(); while let Some(s) = i.next() {
        if s == "--" { r.frei.extend(i.cloned()); break } let Some(o) = s.strip_prefix('-').filter(|o| !o.is_empty()) else { r.frei.push(s.clone()); continue }; let o = o.strip_prefix('-').unwrap_or(o); let (n, w) = o.split_once('=').map_or((o, None), |(n, w)| (n, Some(w.to_string())));
        if let Some(n) = OHNE.iter().find(|x| **x == n) { if w.is_some() { return None } r.ohne.insert(n); } else { let n = MIT.iter().find(|x| **x == n)?; r.mit.insert(n, match w { Some(w) => w, None => i.next()?.clone() }); }
    } Some(r)
}
/// `600x400+100+100`: Grösse; die Lage bestimmt unter Wayland KWin
fn masse(s: &str) -> (f32, f32) { let g = s.split(['+', '-']).next().unwrap_or(""); g.split_once('x').and_then(|(b, h)| Some((b.trim().parse().ok()?, h.trim().parse().ok()?))).map_or((0.0, 0.0), |(b, h): (f32, f32)| (b.clamp(0.0, 1600.0), h.clamp(0.0, 1000.0))) }
pub fn plan(a: &[String]) -> Plan { lesen(a).and_then(|a| planen(&a)).unwrap_or(Plan::Original) }
fn planen(a: &Aufruf) -> Option<Plan> {
    let w = |n: &str| a.mit.get(n).map(|s| s.as_str()); let text = |s: &str| qt(&kd_auf(s)); let knopf = |n: &str, vor: &'static str| w(n).map_or_else(|| t(vor).to_string(), |s| ohne_kuerzel(s, '&')); let (breite, hoehe) = w("geometry").map_or((0.0, 0.0), masse);
    let d = |titel: &'static str| Dialog { titel: w("title").filter(|s| !s.is_empty()).map_or_else(|| t(titel).to_string(), str::to_string), fenstersymbol: w("icon").unwrap_or("").into(), breite, hoehe, ..Default::default() }; let zeigen = |d: Dialog, f: Box<dyn FnOnce(&Dialog, Wahl) -> Ausgabe>| Some(Plan::Zeigen { dialog: Box::new(d), fertig: f, stdin: false });
    // ---- Meldungen und Fragen ----
    for (n, titel, symbol, art) in [("yesno", "Frage", "dialog-question", 2), ("yesnocancel", "Frage", "dialog-question", 3), ("warningyesno", "Warnung", "dialog-warning", 2), ("warningcontinuecancel", "Warnung", "dialog-warning", 4), ("warningyesnocancel", "Warnung", "dialog-warning", 3), ("sorry", "Hinweis", "dialog-warning", 1), ("detailedsorry", "Hinweis", "dialog-warning", 1), ("error", "Fehler", "dialog-error", 1), ("detailederror", "Fehler", "dialog-error", 1), ("msgbox", "Hinweis", "dialog-information", 1)] {
        let Some(s) = w(n) else { continue }; let mut d = Dialog { symbol: symbol.into(), text: text(s), details: if a.frei.len() == 1 { text(&a.frei[0]) } else { String::new() }, ..d(titel) };
        d = match art { 1 => d.knopf(Wahl::Ok, &knopf("ok-label", "OK")), 4 => d.knopf(Wahl::Ok, &knopf("continue-label", "Weiter")).knopf(Wahl::Nein, &knopf("cancel-label", "Abbrechen")), _ => { let d = d.knopf(Wahl::Ok, &knopf("yes-label", "Ja")).knopf(Wahl::Nein, &knopf("no-label", "Nein")); if art == 3 { d.knopf(Wahl::Abbruch, &knopf("cancel-label", "Abbrechen")) } else { d } } };
        return zeigen(d, Box::new(|_, w| Ausgabe::neu("", match w { Wahl::Ok => 0, Wahl::Nein => 1, _ => 2 })))
    }
    // ---- Eingaben: Es kommt immer eine Zeile, nach „Abbrechen“ eine leere ----
    let ok_ab = |d: Dialog| d.knopf(Wahl::Ok, &knopf("ok-label", "OK")).knopf(Wahl::Abbruch, &knopf("cancel-label", "Abbrechen")); let feld = |nr: usize, name: &str, feld: Feld, leer: &str| Teil::Feld { id: format!("feld{nr}"), name: name.into(), feld, leer: leer.into() };
    let erstes = || -> Box<dyn FnOnce(&Dialog, Wahl) -> Ausgabe> { Box::new(|d, w| { let gut = w == Wahl::Ok; let mut s = Zeroizing::new(String::with_capacity(1100)); if gut && let Some(f) = d.felder().next() { s.push_str(f.text()) } s.push('\n'); Ausgabe { text: s, code: !gut as i32 } }) };
    if let Some(s) = w("inputbox") { let mut f = Feld::default(); f.setzen(a.frei.first().map_or("", |s| s)); f.alles(); return zeigen(ok_ab(Dialog { text: text(s), teile: vec![feld(0, "", f, "")], ..d("Eingabe") }), erstes()) }
    if let Some(s) = w("password") { return zeigen(ok_ab(Dialog { symbol: "dialog-password".into(), text: text(s), teile: vec![feld(0, "", Feld::geheim(), t("Passwort"))], ..d("Passwort nötig") }), erstes()) }
    if let Some(s) = w("newpassword") { return zeigen(ok_ab(Dialog { symbol: "dialog-password".into(), text: text(s), gleich: true, teile: vec![feld(0, "", Feld::geheim(), t("Neues Passwort")), feld(1, "", Feld::geheim(), t("Nochmals eingeben"))], ..d("Neues Passwort") }), erstes()) }
    if let Some(p) = w("textbox") {
        let mass = |i: usize| (a.frei.len() == 2).then(|| a.frei[i].parse::<f32>().ok()).flatten().unwrap_or(0.0); let inhalt = if p == "-" { let mut v = vec![]; let _ = std::io::Read::read_to_end(&mut std::io::stdin().lock(), &mut v); v } else { match std::fs::read(p) { Ok(v) => v, Err(e) => return Some(Plan::Sagen { aus: String::new(), fehler: format!("kdialog: could not open file {p}: {e}\n"), code: 0 }) } };
        return zeigen(Dialog { teile: vec![Teil::Text { text: String::from_utf8_lossy(&inhalt).into_owned(), code: true, ende: false }], breite: breite.max(mass(0).min(1600.0)), hoehe: hoehe.max(mass(1).min(1000.0)), ..d("Text") }.knopf(Wahl::Ok, &knopf("ok-label", "OK")), Box::new(|_, w| Ausgabe::neu("", (w != Wahl::Ok) as i32)))
    }
    // ---- Listen ----
    let falsch = |s: &str| Some(Plan::Sagen { aus: String::new(), fehler: format!("Syntax: {s}\n"), code: 255 }); let liste = |zeilen: Vec<Zeile>, art: Listenart, jetzt: Option<usize>| Teil::Liste(Liste { koepfe: vec![], kopf: false, zeilen, art, jetzt, sichtbar: vec![1], suche: String::new(), gesucht: None });
    if let Some(s) = w("combobox") {
        if a.frei.is_empty() { return falsch("--combobox <text> item [item] ...") } let j = w("default").and_then(|v| a.frei.iter().position(|x| x == v)); let z = a.frei.iter().enumerate().map(|(i, s)| Zeile { werte: vec![s.clone(), s.clone()], an: Some(i) == j }).collect();
        return zeigen(ok_ab(Dialog { text: text(s), teile: vec![liste(z, Listenart::Einfach, j)], ..d("Auswahl") }), Box::new(|d, w| Ausgabe::neu(gewaehlt(d).into_iter().next().filter(|_| w == Wahl::Ok).unwrap_or_default() + "\n", (w != Wahl::Ok) as i32)))
    }
    if let Some(s) = w("menu") {
        if a.frei.len() < 2 { return falsch("--menu text tag item [tag item] ...") } let mut z: Vec<Zeile> = a.frei.as_chunks::<2>().0.iter().map(|p| Zeile { werte: p.to_vec(), an: false }).collect(); let j = w("default").and_then(|v| z.iter().position(|x| x.werte[1] == v)).unwrap_or(0); z[j].an = true;
        return zeigen(ok_ab(Dialog { text: text(s), teile: vec![liste(z, Listenart::Einfach, Some(j))], ..d("Auswahl") }), Box::new(|d, w| if w == Wahl::Ok { Ausgabe::neu(gewaehlt(d).into_iter().next().unwrap_or_default() + "\n", 0) } else { Ausgabe::neu("", 1) }))
    }
    if let Some((s, art)) = w("checklist").map(|s| (s, Listenart::Haken)).or(w("radiolist").map(|s| (s, Listenart::Radio))) {
        if a.frei.len() < 3 { return falsch(if art == Listenart::Haken { "--checklist text tag item on/off [tag item on/off] ..." } else { "--radiolist text tag item on/off [tag item on/off] ..." }) } let mut z: Vec<Zeile> = a.frei.as_chunks::<3>().0.iter().map(|p| Zeile { werte: p[..2].to_vec(), an: p[2] == "on" }).collect();
        let j = z.iter().rposition(|z| z.an); if art == Listenart::Radio { for (i, z) in z.iter_mut().enumerate() { z.an = Some(i) == j } } let einzeln = a.ohne.contains("separate-output"); let d = ok_ab(Dialog { text: text(s), teile: vec![liste(z, art, if art == Listenart::Radio { j } else { None })], ..d("Auswahl") });
        return zeigen(d, if art == Listenart::Radio { Box::new(|d, w| Ausgabe::neu(gewaehlt(d).into_iter().next().filter(|_| w == Wahl::Ok).unwrap_or_default() + "\n", (w != Wahl::Ok) as i32)) } else { Box::new(move |d, w| { if w != Wahl::Ok { return Ausgabe::neu("", 1) } let v = gewaehlt(d); let s: String = if einzeln { v.iter().filter(|t| !t.is_empty()).map(|t| format!("{t}\n")).collect() } else { v.iter().map(|t| format!("\"{t}\" ")).collect() }; Ausgabe::neu(if einzeln || s.is_empty() { s } else { s + "\n" }, 0) }) })
    }
    if let Some(s) = w("progressbar") { return Some(Plan::Fortschritt(fortschritt::Auftrag { titel: w("title").unwrap_or("").into(), text: text(s), hoechst: if a.frei.len() == 1 { a.frei[0].trim().parse().unwrap_or(0) } else { 100 }, symbol: w("icon").unwrap_or("").into(), breite })) }
    if a.ohne.contains("slider") {
        if a.frei.len() != 4 { return falsch("--slider text [min] [max] [step]") } let z = |i: usize| a.frei[i].trim().parse::<i32>().unwrap_or(0) as f64; let (min, max) = (z(1), z(2).max(z(1)));
        return zeigen(ok_ab(Dialog { text: text(&a.frei[0]), teile: vec![Teil::Regler { wert: min, min, max, schritt: z(3).max(1.0), zeigen: true, live: false }], ..d("Wert einstellen") }), Box::new(|d, w| if w == Wahl::Ok { Ausgabe::neu(zahl(d.regler_wert()) + "\n", 0) } else { Ausgabe::neu("", 1) }))
    } None
}
/// Kennungen der gewählten Zeilen
fn gewaehlt(d: &Dialog) -> Vec<String> { d.liste().map(|l| l.zeilen.iter().filter(|z| z.an).map(|z| z.werte[0].clone()).collect()).unwrap_or_default() }
#[cfg(test)]
pub mod tests {
    use super::*;
    pub fn s(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }
    pub fn antwort(p: Plan, w: Wahl, tun: impl FnOnce(&mut Dialog)) -> (String, i32) { match p { Plan::Zeigen { mut dialog, fertig, .. } => { tun(&mut dialog); let a = fertig(&dialog, w); (a.text.to_string(), a.code) } _ => panic!("kein Fenster") } }
    fn an(d: &mut Dialog, v: &[usize]) { for (i, z) in d.liste_mut().unwrap().zeilen.iter_mut().enumerate() { z.an = v.contains(&i) } }
    #[test] fn fragen() {
        for (w, c) in [(Wahl::Ok, 0), (Wahl::Nein, 1), (Wahl::Abbruch, 2), (Wahl::Zu, 2)] { assert_eq!(antwort(plan(&s(&["--title", "T", "--yesnocancel", "Weiter\\nso?"])), w, |d| { assert_eq!((d.text.as_str(), d.knoepfe.len(), d.titel.as_str()), ("Weiter\nso?", 3, "T")) }), (String::new(), c)) }
        assert_eq!(antwort(plan(&s(&["--yesno=x", "--yes-label", "&Tun", "Einzelheiten"])), Wahl::Ok, |d| { assert_eq!((d.knoepfe[0].text.as_str(), d.details.as_str(), d.symbol.as_str()), ("Tun", "Einzelheiten", "dialog-question")) }).1, 0); assert_eq!(antwort(plan(&s(&["--warningcontinuecancel", "x"])), Wahl::Nein, |d| assert_eq!(d.knoepfe[1].text, "Abbrechen")).1, 1);
        assert_eq!(antwort(plan(&s(&["-error", "a", "--geometry", "600x400+100+100"])), Wahl::Ok, |d| assert_eq!((d.breite, d.hoehe), (600.0, 400.0))).1, 0); assert_eq!(antwort(plan(&s(&["--msgbox", "--yesno"])), Wahl::Ok, |d| assert_eq!(d.text, "--yesno")).1, 0);
    }
    #[test] fn eingaben() {
        assert_eq!(antwort(plan(&s(&["--inputbox", "Name", "vor"])), Wahl::Ok, |d| assert_eq!(d.felder().next().unwrap().text(), "vor")), ("vor\n".into(), 0)); assert_eq!(antwort(plan(&s(&["--inputbox", "Name", "vor"])), Wahl::Zu, |_| ()), ("\n".into(), 1)); assert_eq!(antwort(plan(&s(&["--password", "P"])), Wahl::Ok, |d| { crate::fenster::Inhalt::feld(d, "feld0").unwrap().setzen("ge heim") }), ("ge heim\n".into(), 0)); antwort(plan(&s(&["--newpassword", "P"])), Wahl::Ok, |d| assert!(d.gleich && d.felder().count() == 2));
        assert_eq!(antwort(plan(&s(&["--slider", "Laut", "0", "10", "2"])), Wahl::Ok, |d| { let mut l = crate::fenster::Lage::neu(); crate::fenster::Inhalt::regler(d, "regler", 0.42, &mut l) }), ("4\n".into(), 0));
    }
    #[test] fn listen() {
        let m = ["--menu", "Was?", "a", "Eins", "b", "Zwei", "--default", "Zwei"]; assert_eq!(antwort(plan(&s(&m)), Wahl::Ok, |_| ()), ("b\n".into(), 0)); assert_eq!(antwort(plan(&s(&m)), Wahl::Abbruch, |_| ()), (String::new(), 1)); let c = ["--checklist", "Was?", "a", "Eins", "on", "b", "Zwei", "off", "c", "Drei", "on"]; assert_eq!(antwort(plan(&s(&c)), Wahl::Ok, |_| ()), ("\"a\" \"c\" \n".into(), 0)); assert_eq!(antwort(plan(&s(&[&["--separate-output"], &c[..]].concat())), Wahl::Ok, |d| an(d, &[1, 2])), ("b\nc\n".into(), 0)); assert_eq!(antwort(plan(&s(&c)), Wahl::Ok, |d| an(d, &[])), (String::new(), 0));
        assert_eq!(antwort(plan(&s(&["--radiolist", "Was?", "a", "Eins", "off", "b", "Zwei", "on"])), Wahl::Ok, |_| ()), ("b\n".into(), 0)); assert_eq!(antwort(plan(&s(&["--radiolist", "Was?", "a", "Eins", "off", "b", "Zwei", "on"])), Wahl::Zu, |_| ()), ("\n".into(), 1)); assert_eq!(antwort(plan(&s(&["--combobox", "W", "x", "y", "--default", "y"])), Wahl::Ok, |_| ()), ("y\n".into(), 0)); assert!(matches!(plan(&s(&["--menu", "Was?", "a"])), Plan::Sagen { code: 255, .. }));
    }
    #[test] fn weitergeben() {
        for v in [&["--getopenfilename", "."][..], &["--passivepopup", "x", "5"], &["--yesno", "x", "--dontagain", "a:b"], &["--version"], &["--help"], &["--imgbox", "x"], &["--unfug"], &["--yesno"], &[], &["--getcolor"], &["--calendar", "x"], &["-platform", "xcb", "--yesno", "x"]] { assert!(matches!(plan(&s(v)), Plan::Original), "{v:?}") }
        assert!(matches!(plan(&s(&["--progressbar", "Lädt", "12", "--title", "T"])), Plan::Fortschritt(a) if a == fortschritt::Auftrag { titel: "T".into(), text: "Lädt".into(), hoechst: 12, ..Default::default() }));
    }
}
