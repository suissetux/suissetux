// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite „Firewall“: wer von aussen auf diesen PC darf
use crate::{app::*, daten::*, firewall::{self, Auftrag, DIENSTE, Offen, Politik, Protokoll, Regel}, stil::{self, mittel}, t, teile::{Bau, El}, zeichen};
use iced::{Fill, widget::{Column, column, text, text_input}};

const PROTOKOLLE: [&str; 3] = ["Beide", "TCP", "UDP"];
/// Regel in einem Satz, ohne Fachworte
fn satz(r: &Regel) -> String {
    let was = t(match (r.erlaubt, r.hinaus) { (true, false) => "Von aussen erlaubt", (false, false) => "Von aussen gesperrt", (true, true) => "Nach aussen erlaubt", (false, true) => "Nach aussen gesperrt" });
    let mut v = vec![was.to_string()]; if !r.ports.is_empty() { v.push(format!("{} {}{}", t("Port"), r.ports.replace(':', "–").replace(',', ", "), match r.proto { Protokoll::Beide => "", Protokoll::Tcp => " TCP", Protokoll::Udp => " UDP" })) } if !r.adresse.is_empty() { v.push(r.adresse.clone()) } v.join(" · ")
}
fn tat(a: Auftrag) -> Message { Message::Tat(Tat::Firewall(a)) }

impl App {
    pub(crate) fn firewall<'a>(&'a self, b: Bau, x: &'a Firewall) -> Vec<El<'a>> {
        let f = b.f; let achtung = |s: &'static str| -> El<'a> { text(t(s)).size(stil::px(13.0)).color(f.gefahr).into() }; let mut aus = vec![b.karte(vec![b.zeile_mit(Some(zeichen::VPN), t("Firewall"), if x.an { t("Weist Verbindungen von aussen ab, die Sie nicht erlaubt haben") } else { t("Ausgeschaltet: Andere Geräte im Netz erreichen diesen PC ungehindert") }, b.schalter(x.an, tat(Auftrag::An(!x.an))), Some("Firewall"))])]; if !x.an { return aus }
        aus.push(column![b.ueberschrift("Dienste für das eigene Netz"), b.karte(DIENSTE.iter().map(|d| { let an = d.an(x); let s = b.schalter(an, tat(Auftrag::Dienst(d.kennung.into(), !an))); if d.gesperrt(x) { b.zeile_frei(None, t(d.name), Some(achtung("Ganz oder teilweise gesperrt: Eine Ihrer eigenen Regeln geht vor")), s, None) } else { b.zeile_mit(None, t(d.name), t(d.wozu), s, None) } }).collect())].spacing(8).into());
        let mut z: Vec<El> = firewall::eigene(x).map(|r| { let s = satz(r); let (titel, unter) = if r.besonders { (if r.name.is_empty() { r.zeile.trim_start_matches("ufw ").to_string() } else { r.name.clone() }, t("Besondere Regel, von Hand angelegt").to_string()) } else if r.name.is_empty() { (s, String::new()) } else { (r.name.clone(), s) }; b.zeile_mit(None, titel, unter, b.knopf("Entfernen", tat(Auftrag::Weg(r.zeile.clone()))), None) }).collect();
        z.push(b.zeile("Regel hinzufügen", t("Einen Port, ein Gerät oder ein ganzes Netz erlauben oder sperren"), b.knopf("Neue Regel", Message::Oeffnen(Dialog::Regel { erlaubt: true, hinaus: false, proto: Protokoll::Beide, ports: String::new(), adresse: String::new(), name: String::new(), fehler: None })))); aus.push(column![b.ueberschrift("Eigene Regeln"), b.karte(z)].spacing(8).into());
        if !x.horcher.is_empty() { aus.push(column![b.ueberschrift("Programme, die auf Verbindungen warten"), b.karte(x.horcher.iter().map(|h| b.zeile_mit(None, if h.programm.is_empty() { t("Systemdienst").to_string() } else { h.programm.clone() }, format!("{} {} {}", t("Port"), h.port, if h.udp { "UDP" } else { "TCP" }), match h.offen { Offen::Nein => b.stand(true, t("Geschützt")), Offen::Teils => b.stand(false, t("Im eigenen Netz erreichbar")), Offen::Ja => text(t("Für alle erreichbar")).size(stil::px(14.0)).color(f.gefahr).font(mittel()).into() }, None)).collect())].spacing(8).into()) }
        let wahl = |p: Politik| (p == Politik::Erlauben) as usize;
        let zeile = |titel: &'static str, normal: &'static str, warnung: Option<&'static str>, p: Politik, m: fn(Politik) -> Auftrag| -> El<'a> { let s = b.segmente(vec![("Sperren", tat(m(Politik::Abweisen))), ("Erlauben", tat(m(Politik::Erlauben)))], Some(wahl(p))); match warnung { None => b.zeile_breit(titel, t(normal), s), Some(w) => b.zeile_frei(None, t(titel), Some(achtung(w)), s, Some(titel)) } };
        aus.push(column![b.ueberschrift("Grundregeln"), b.karte(vec![
            zeile("Alles andere von aussen", "Empfohlen: sperren", (x.herein == Politik::Erlauben).then_some("Damit schützt die Firewall nicht mehr"), x.herein, Auftrag::Herein),
            zeile("Alles andere nach aussen", "Empfohlen: erlauben", (x.hinaus == Politik::Abweisen).then_some("Ohne eigene Regeln geht so kein Internet"), x.hinaus, Auftrag::Hinaus),
            b.zeile("Abgewiesene Verbindungen aufzeichnen", t("Hilft bei der Fehlersuche, steht im Systemprotokoll"), b.schalter(x.protokoll, tat(Auftrag::Protokoll(!x.protokoll)))),
            b.zeile("Auf Standard zurücksetzen", t("Entfernt eigene Regeln, KDE Connect bleibt erlaubt"), b.gefahr("Zurücksetzen", Message::Oeffnen(Dialog::FirewallAbWerk)))])].spacing(8).into()); aus
    }

    pub(crate) fn firewalldialog<'a>(&'a self, d: &'a Dialog, b: Bau) -> Option<(String, El<'a>, Vec<El<'a>>)> {
        let f = b.f; let zu = || b.knopf("Abbrechen", Message::DialogZu); let feld = |i: usize, name: &'static str, w: &'a str, platz: &'static str| -> El<'a> { let e = text_input(platz, w).on_input(move |s| Message::Eingabe(i, Geheim(s))).on_submit(Message::DialogOk).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); column![b.matt(t(name), 13.0), if i == 0 { e.id(EINGABE) } else { e }].spacing(5).width(Fill).into() };
        Some(match d {
            Dialog::Regel { erlaubt, hinaus, proto, ports, adresse, name, fehler } => {
                let teil = |s: &'static str, i: El<'a>| -> El<'a> { column![b.matt(t(s), 13.0), i].spacing(5).into() };
                let mut s = Column::new().spacing(14).push(teil("Verbindungen", b.segmente(vec![("Erlauben", Message::Regelwahl(0, 0)), ("Sperren", Message::Regelwahl(0, 1))], Some(!erlaubt as usize)))).push(teil("Richtung", b.segmente(vec![("Von aussen", Message::Regelwahl(1, 0)), ("Nach aussen", Message::Regelwahl(1, 1))], Some(*hinaus as usize))))
                    .push(feld(0, "Port", ports, "8080, 5000-5010")).push(teil("Art", b.segmente(PROTOKOLLE.iter().enumerate().map(|(i, n)| (*n, Message::Regelwahl(2, i as u8))).collect(), Protokoll::ALLE.iter().position(|p| p == proto)))).push(feld(1, if *hinaus { "Nur zu dieser Adresse (leer: alle)" } else { "Nur von dieser Adresse (leer: alle)" }, adresse, "192.168.1.0/24")).push(feld(2, "Bezeichnung (freiwillig)", name, ""));
                if let Some(e) = fehler { s = s.push(text(t(e)).size(stil::px(14.0)).color(f.gefahr)) } (t("Neue Regel").into(), s.into(), vec![zu(), b.haupt("Hinzufügen", Some(Message::DialogOk))]) }
            Dialog::FirewallAbWerk => (t("Firewall zurücksetzen?").into(), b.matt(t("Alle eigenen Regeln und Freigaben werden entfernt. Danach gilt wieder die Einstellung ab Installation."), 14.5).into(), vec![zu(), b.gefahr("Zurücksetzen", Message::DialogOk)]),
            _ => return None,
        })
    }
}
/// Eingaben des Dialogs prüfen: Auftrag oder was daran nicht stimmt
pub fn regel_pruefen(erlaubt: bool, hinaus: bool, proto: Protokoll, ports: &str, adresse: &str, name: &str) -> Result<Auftrag, &'static str> {
    let p = if ports.trim().is_empty() { String::new() } else { firewall::ports(ports).ok_or("Port bitte so eingeben: 8080 oder 5000-5010")? }; let a = if adresse.trim().is_empty() { String::new() } else { firewall::adresse(adresse).ok_or("Adresse bitte so eingeben: 192.168.1.20 oder 192.168.1.0/24")? };
    if p.is_empty() && a.is_empty() { return Err("Bitte einen Port oder eine Adresse angeben") } Ok(Auftrag::Neu { erlaubt, hinaus, proto, ports: p, adresse: a, name: firewall::name(name) })
}
/// Name und Erklärung der Dienste und der Protokolle, für die Prüfung der Übersetzungen
pub fn texte() -> impl Iterator<Item = &'static str> { DIENSTE.iter().flat_map(|d| [d.name, d.wozu]).chain(["Beide"]) }
