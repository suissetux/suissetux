// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite „Wiederherstellung“: frühere Stände des Systems ansehen, erstellen, zur Probe starten und behalten (nur auf Btrfs)
use crate::{app::*, daten::*, stil::{self, halbfett, mittel}, t, teile::{Bau, El}, texte::tf, zeichen};
use iced::{Fill, widget::{Column, column, container, text, text_input}};
use kern::sprache::{Sprache, aktuell};
pub use staende::{Befund, Eintrag, Uebersicht};

/// Was die Kontrollinstanz prüft, in Worten: (Kennung, in Ordnung, Fehler)
const BEFUNDE: [(&str, &str); 10] = [("dienste", "Ein wichtiger Dienst läuft nicht"), ("anmeldung", "Die Anmeldung ist nicht in Ordnung"), ("oberflaeche", "Die Desktop-Oberfläche ist heute abgestürzt"), ("grafik", "Der Treiber der Grafikkarte läuft nicht"), ("ton", "Keine Soundkarte gefunden"), ("kern", "Der Kernel meldet Fehler an einem Gerät"),
    ("standby", "Der PC ist nicht aus dem Standby aufgewacht"), ("pakete", "Installierte Pakete sind unvollständig"), ("dateisystem", "Das Laufwerk hat Fehler beim Lesen oder Schreiben"), ("laufwerk", "Ein Laufwerk meldet, dass es bald ausfällt")];
const PROBE: &str = "Der PC startet neu und zeigt diesen Stand. Ihr jetziges System bleibt, wie es ist, und ein weiterer Neustart führt dorthin zurück. Persönliche Dateien ändern sich nicht. Speichern Sie vorher offene Arbeiten.";

/// Was der Mensch hier auslösen kann; `worte` sind die Angaben für das Programm mit Rechten
#[derive(Clone, Debug, PartialEq)]
pub enum Standtat { Anlegen(String), Loeschen(u32), Probe(u32), AllesLoeschen, Behalten, Nochmals, Anhalten(bool), Neustart }
impl Standtat {
    pub fn worte(&self) -> Option<Vec<String>> {
        let w = |v: &[&str]| Some(v.iter().map(|x| (*x).to_owned()).collect()); match self { Self::Anlegen(n) => w(&["anlegen", n]), Self::Loeschen(n) => w(&["loeschen", &n.to_string()]), Self::Probe(n) => w(&["probe", &n.to_string()]), Self::AllesLoeschen => w(&["werk-alles"]), Self::Behalten => w(&["behalten"]), Self::Nochmals => w(&["nochmals"]), Self::Anhalten(an) => w(&[if *an { "anhalten" } else { "weiter" }]), Self::Neustart => None }
    }
    /// Danach startet der PC neu. Nach „Behalten“ heisst das laufende System erst mit dem nächsten Start wieder ganz normal
    pub fn neustart(&self) -> bool { matches!(self, Self::Probe(_) | Self::AllesLoeschen | Self::Nochmals | Self::Neustart) }
}
fn zeit(z: u64) -> String { let Some(d) = chrono::DateTime::from_timestamp(z as i64, 0) else { return String::new() }; d.with_timezone(&chrono::Local).format(if aktuell() == Sprache::En { "%-d %b %Y, %H:%M" } else { "%d.%m.%Y, %H:%M" }).to_string() }
fn name(e: &Eintrag) -> String { match e.art.as_str() { "geprueft" => t("Geprüfter Stand").into(), "werk" => t("Werkzustand").into(), _ if !e.name.is_empty() => e.name.clone(), _ => zeit(e.zeit) } }
fn herkunft(e: &Eintrag) -> String {
    let was = t(match (e.art.as_str(), e.anlass.as_str()) { ("geprueft", _) => "An drei Tagen geprüft und für gut befunden", ("werk", _) => "Gleich nach der Installation, bleibt immer erhalten", (_, "hand") => "Selbst erstellt", (_, "zurueck") => "Vor dem Wechsel zu einem früheren Stand", _ => "Vor einem Update" });
    if e.art != "normal" || !e.name.is_empty() { format!("{} · {was} · Linux {}", zeit(e.zeit), e.kern) } else { format!("{was} · Linux {}", e.kern) }
}
fn tat(s: Standtat) -> Message { Message::Tat(Tat::Stand(s)) }

impl App {
    pub(crate) fn wiederherstellung<'a>(&'a self, b: Bau, x: &'a Option<Uebersicht>) -> Vec<El<'a>> {
        let f = b.f; let Some(u) = x else { return vec![b.karte(vec![b.zeile_mit(Some(zeichen::UHR), t("Frühere Stände"), t("Gibt es nur auf dem Dateisystem Btrfs, das bei der Installation gewählt wird. Auf diesem PC sichert Timeshift das System."), b.knopf("Timeshift öffnen", Message::Tat(Tat::Timeshift)), Some("Frühere Stände"))])] };
        let mut aus: Vec<El> = vec![]; let beschaeftigt = self.wartet_auf_passwort();
        if let Some(n) = u.probe {
            let wer = u.staende.iter().find(|e| e.nr == n).map_or_else(String::new, |e| if e.art == "normal" && e.name.is_empty() { tf("Stand vom {d}", &[("{d}", &zeit(e.zeit))]) } else { name(e) });
            let erklaert = if u.automatisch { t("Das System kam nach dem letzten Update zweimal nicht bis zur Anmeldung. Darum läuft jetzt von selbst dieser frühere Stand. Ihre Dateien sind unverändert.") } else { t("Schauen Sie sich in Ruhe um. Ohne Entscheid läuft nach dem nächsten Neustart wieder Ihr bisheriges System. Programme lassen sich so lange nicht installieren.") };
            let k = b.knoepfe(vec![b.haupt("Diesen Stand behalten", (!beschaeftigt).then(|| Message::Oeffnen(Dialog::StandBehalten))), if u.automatisch { b.knopf("Update nochmals versuchen", Message::Oeffnen(Dialog::StandNeustart { nochmals: true })) } else { b.knopf("Zurück zum bisherigen System", Message::Oeffnen(Dialog::StandNeustart { nochmals: false })) }]);
            aus.push(container(column![b.txt(tf("Sie probieren gerade aus: {n}", &[("{n}", &wer)]), 17.0).font(halbfett()), b.matt(erklaert, 14.0), k].spacing(12)).padding([18, 20]).width(Fill).style(move |_| { let mut s = stil::karte(f); s.background = Some(stil::misch(f.karte, f.akzent, 0.1).into()); s.border.color = f.akzent; s }).into());
        }
        // Zustand
        let schlecht: Vec<&Befund> = u.befunde.iter().filter(|x| !x.gut).collect(); let wann = tf("Zuletzt geprüft: {d}", &[("{d}", &zeit(u.geprueft_am))]);
        let mut z: Vec<El> = vec![if u.angehalten { b.zeile_mit(Some(zeichen::INFO), t("Zustand"), t("Sie haben angegeben, dass etwas nicht stimmt. Der geprüfte Stand bleibt, wie er ist."), b.knopf("Alles wieder gut", tat(Standtat::Anhalten(false))), Some("Zustand")) }
            else if u.geprueft_am == 0 { b.zeile_mit(Some(zeichen::VPN), t("Zustand"), t("Nach jedem Start und jedem Update wird neu geprüft. Das dauert etwa eine Minute."), b.stand(false, t("Wird geprüft …")), Some("Zustand")) }
            else { b.zeile_mit(Some(zeichen::VPN), t("Zustand"), wann, if schlecht.is_empty() { b.stand(true, t("Alles in Ordnung")) } else { text(t("Etwas stimmt nicht")).size(stil::px(14.0)).color(f.gefahr).font(mittel()).into() }, Some("Zustand")) }];
        for s in &schlecht { if let Some(w) = BEFUNDE.iter().find(|w| w.0 == s.was) { z.push(b.zeile_mit(None, t(w.1), s.zusatz.as_str(), iced::widget::space(), None)) } }
        if u.probe.is_none() && !u.angehalten {
            if u.tage > 0 && u.tage < u.noetig { z.push(b.zeile("Nächster geprüfter Stand", tf("An {n} von {m} Tagen lief das System seit dem letzten Update gut.", &[("{n}", &u.tage.to_string()), ("{m}", &u.noetig.to_string())]), iced::widget::space())) }
            z.push(b.zeile("Haben Sie selbst ein Problem bemerkt?", t("Dann wird dieser Zustand nicht zum geprüften Stand."), b.knopf("Etwas stimmt nicht", tat(Standtat::Anhalten(true)))));
        }
        aus.push(column![b.ueberschrift("Zustand dieses Systems"), b.karte(z), b.hinweis(t("Geprüft wird nur auf diesem PC, nichts davon verlässt ihn."))].spacing(8).into());
        // Stände
        let mut z: Vec<El> = vec![]; let probe = u.probe.is_some();
        if !probe { z.push(b.zeile("Stand erstellen", t("Hält das System fest, wie es jetzt ist. Vor jedem Update geschieht das von selbst."), b.haupt("Erstellen", (!beschaeftigt).then(|| Message::Oeffnen(Dialog::StandNeu { name: String::new() }))))) }
        for e in &u.staende {
            let m = if u.probe == Some(e.nr) { b.stand(true, t("Läuft gerade")) } else if probe { iced::widget::space().into() } else { let mut k = vec![b.knopf("Ausprobieren", Message::Oeffnen(Dialog::StandProbe { nr: e.nr, name: name(e) }))]; if e.art == "normal" { k.push(b.gefahr("Löschen", Message::Oeffnen(Dialog::StandWeg { nr: e.nr, name: name(e) }))) } b.knoepfe(k) };
            z.push(b.zeile_mit(Some(match e.art.as_str() { "geprueft" => zeichen::VPN, "werk" => zeichen::SCHLOSS, _ => zeichen::UHR }), name(e), herkunft(e), m, None));
        }
        aus.push(column![b.ueberschrift("Frühere Stände"), b.karte(z), b.hinweis(t("Die sechs neusten bleiben, ältere verschwinden von selbst. Alle stehen beim Einschalten auch im Bootmenü. Persönliche Dateien gehören nicht dazu: Dafür braucht es eine eigene Sicherung auf einem anderen Laufwerk."))].spacing(8).into());
        if !probe && u.staende.iter().any(|e| e.art == "werk") { aus.push(b.karte(vec![b.zeile("Alles löschen und neu beginnen", t("Zurück zum Werkzustand, alle persönlichen Dateien werden gelöscht. Zum Beispiel vor dem Verkauf."), b.gefahr("Alles löschen", Message::Oeffnen(Dialog::StandAlles { sicher: false })))])) }
        aus
    }
    pub(crate) fn standdialog<'a>(&'a self, d: &'a Dialog, b: Bau) -> Option<(String, El<'a>, Vec<El<'a>>)> {
        let f = b.f; let zu = || b.knopf("Abbrechen", Message::DialogZu); let satz = |s: &'static str| -> El<'a> { b.matt(t(s), 14.5).into() };
        Some(match d {
            Dialog::StandNeu { name } => (t("Stand erstellen").into(), Column::new().spacing(6).push(b.matt(t("Name (freiwillig)"), 13.0)).push(text_input("", name).id(EINGABE).on_input(|s| Message::Eingabe(0, Geheim(s))).on_submit(Message::DialogOk).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f))).push(b.matt(t("Zum Beispiel: Vor dem neuen Grafiktreiber"), 13.0)).into(), vec![zu(), b.haupt("Erstellen", Some(Message::DialogOk))]),
            Dialog::StandProbe { name, .. } => (tf("„{n}“ ausprobieren?", &[("{n}", name)]), satz(PROBE), vec![zu(), b.haupt("Neu starten", Some(Message::DialogOk))]),
            Dialog::StandWeg { name, .. } => (tf("„{n}“ löschen?", &[("{n}", name)]), satz("Dorthin gibt es danach kein Zurück. Ihr jetziges System ändert sich nicht."), vec![zu(), b.gefahr("Löschen", Message::DialogOk)]),
            Dialog::StandBehalten => (t("Diesen Stand behalten?").into(), satz("Er wird zu Ihrem normalen System. Das bisherige bleibt als Stand erhalten, Sie können also jederzeit wieder wechseln. Ihr Passwort bleibt das heutige."), vec![zu(), b.haupt("Behalten", Some(Message::DialogOk))]),
            Dialog::StandNeustart { nochmals } => (t(if *nochmals { "Update nochmals versuchen?" } else { "Zurück zum bisherigen System?" }).into(), satz(if *nochmals { "Der PC startet neu in das System mit dem Update. Klappt es wieder zweimal nicht, landen Sie von selbst hier." } else { "Der PC startet neu. Speichern Sie vorher offene Arbeiten." }), vec![zu(), b.haupt("Neu starten", Some(Message::DialogOk))]),
            Dialog::StandAlles { sicher } => (t("Wirklich alles löschen?").into(), column![satz("Alle Benutzer verlieren ihre Dateien, Programme und Einstellungen. Das System ist danach wie am ersten Tag. Ihr Benutzername und Ihr heutiges Passwort bleiben, damit Sie sich anmelden können. Gelöschtes lässt sich nicht zurückholen."), iced::widget::row![b.schalter(*sicher, Message::Eingabe(0, Geheim::default())), b.txt(t("Ich habe alles gesichert, was ich behalten will"), 14.5)].spacing(12).align_y(iced::Center)].spacing(16).into(), vec![zu(), if *sicher { b.gefahr("Alles löschen", Message::DialogOk) } else { b.still("Alles löschen") }]),
            _ => return None,
        })
    }
}
pub fn texte() -> impl Iterator<Item = &'static str> { BEFUNDE.iter().map(|b| b.1).chain([PROBE]) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn worte() { assert_eq!(Standtat::Anlegen("a b".into()).worte().unwrap(), ["anlegen", "a b"]); assert_eq!(Standtat::Anhalten(false).worte().unwrap(), ["weiter"]); assert!(Standtat::Neustart.worte().is_none() && Standtat::Neustart.neustart() && !Standtat::Behalten.neustart()) }
    /// Jeder Befund der Kontrollinstanz hat hier einen Satz
    #[test] fn jeder_befund_hat_worte() { let q = include_str!("../../system/staende/src/kontrolle.rs"); let v: Vec<&str> = q.split("v.push(b(\"").skip(1).map(|x| x.split('"').next().unwrap()).collect(); assert_eq!(v, BEFUNDE.map(|b| b.0)) }
}
