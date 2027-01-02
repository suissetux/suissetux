// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite „Drucker“: einrichten, Standard bestimmen, einstellen, Aufträge abbrechen
use crate::{app::*, daten::*, stil::{self, deck}, t, teile::{Bau, El}, texte::tf, zeichen};
use iced::{Alignment::Center, Color, Fill, widget::{Column, Row, column, container, row, space, text, text_input}};

/// Was der Drucker gerade macht, in einem Satz
fn zustand(d: &Drucker) -> String {
    if d.weg { return [t("Nicht verbunden").to_string(), d.ort.clone()].into_iter().chain((d.auftraege > 0).then(|| wartend(d))).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ") }
    let s = match (d.stand, d.grund) { (Druckstand::Bereit, None) if d.offen => t("Wird geprüft …").into(), (Druckstand::Angehalten, Some(g)) => format!("{} · {}", t("Angehalten"), t(g)), (Druckstand::Angehalten, None) => t("Angehalten").into(), (_, Some(g)) => t(g).into(), (Druckstand::Druckt, None) => t("Druckt gerade").into(), (Druckstand::Bereit, None) => t("Bereit").into() };
    [s, d.ort.clone()].into_iter().chain((d.auftraege > 0).then(|| wartend(d))).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}
fn wartend(d: &Drucker) -> String { if d.auftraege == 1 { t("1 Auftrag").into() } else { tf("{n} Aufträge", &[("{n}", &d.auftraege.to_string())]) } }
fn wertname(o: &Druckoption) -> String { o.werte.iter().find(|w| w.0 == o.jetzt).map_or_else(|| if o.jetzt.is_empty() { t("Auswählen").into() } else { o.jetzt.clone() }, |w| w.1.clone()) }

impl App {
    pub(crate) fn drucker<'a>(&'a self, b: Bau, x: &'a Druckseite) -> Vec<El<'a>> {
        if !x.dienst { return vec![b.karte(vec![b.zeile_mit(Some(zeichen::DRUCKER), t("Der Druckdienst antwortet nicht"), t("Meist hilft es, den PC neu zu starten"), space(), None)])] }
        let mut aus: Vec<El> = vec![];
        if x.drucker.is_empty() { aus.push(b.karte(vec![b.zeile_mit(Some(zeichen::DRUCKER), t("Noch kein Drucker eingerichtet"), t("Drucker einschalten und unten auswählen"), space(), None)])) }
        else { let mut v = vec![b.ueberschrift("Meine Drucker")]; v.extend(x.drucker.iter().map(|d| self.druckerkarte(b, d, x.drucker.len() > 1))); aus.push(Column::with_children(v).spacing(10).into()); aus.push(b.karte(vec![b.zeile("An Toner und Tinte erinnern", t("Mitteilung, sobald nur noch 20 % oder weniger da sind"), b.schalter(x.erinnern, Message::Tat(Tat::TonerErinnern(!x.erinnern))))])) }
        if !x.auftraege.is_empty() { aus.push(column![b.ueberschrift("Druckaufträge"), b.karte(x.auftraege.iter().map(|a| b.zeile_mit(Some(zeichen::SEITE), a.titel.as_str(), format!("{} · {}", a.drucker, if a.laeuft { t("Wird gedruckt") } else { t("Wartet") }), b.knopf("Abbrechen", Message::Tat(Tat::AuftragWeg(a.nr))), None)).collect())].spacing(8).into()) }
        aus.push(self.neue_drucker(b, x.anbieten)); aus
    }
    fn druckerkarte<'a>(&'a self, b: Bau, d: &'a Drucker, mehrere: bool) -> El<'a> {
        let auf = self.druck_offen.as_deref() == Some(d.kennung.as_str()); let k = |s: &Drucker| s.kennung.clone(); let mut rechts = vec![];
        if mehrere { rechts.push(if d.standard { b.stand(true, t("Standard")) } else { b.knopf("Als Standard", Message::Tat(Tat::DruckerStandard(k(d)))) }) }
        rechts.push(b.knopf_mit(if auf { "Schliessen" } else { "Einstellungen" }, if auf { zeichen::OBEN } else { zeichen::UNTEN }, Message::DruckerAuf(k(d))));
        let mut z = vec![b.zeile_mit(Some(zeichen::DRUCKER), d.name.as_str(), zustand(d), b.knoepfe(rechts), None)]; if !auf { return b.karte(z) }
        for t in &d.tinte { z.push(self.tintenzeile(b, t)) }
        let wahl = |o: &'a Druckoption| b.zeile_mit(None, o.name.as_str(), "", b.wahl(Feld::Druckoption(d.kennung.clone(), o.schluessel.clone()), wertname(o)), None);
        z.extend(d.optionen.iter().filter(|o| o.rang > 0).map(wahl)); let weitere = d.optionen.iter().filter(|o| o.rang == 0).count();
        if weitere > 0 { z.push(b.zeile("Weitere Einstellungen", if self.druck_mehr { t("Bezeichnungen des Herstellers").to_string() } else { tf("{n} vom Hersteller", &[("{n}", &weitere.to_string())]) }, b.knopf_mit(if self.druck_mehr { "Ausblenden" } else { "Anzeigen" }, if self.druck_mehr { zeichen::OBEN } else { zeichen::UNTEN }, Message::DruckerMehr))); if self.druck_mehr { z.extend(d.optionen.iter().filter(|o| o.rang == 0).map(wahl)) } }
        let angehalten = d.stand == Druckstand::Angehalten; let probe = self.warten.iter().any(|w| *w == format!("testseite {}", d.kennung));
        z.push(b.zeile("Testseite", t("Zeigt, ob Farben und Ränder stimmen"), if probe { b.still("Wird gesendet …") } else { b.knopf("Testseite drucken", Message::Tat(Tat::Testseite(k(d)))) }));
        z.push(b.zeile_mit(None, t(if angehalten { "Drucker ist angehalten" } else { "Drucker anhalten" }), t("Aufträge warten, bis es weitergeht"), b.schalter(angehalten, Message::Tat(Tat::DruckerAnhalten(k(d), !angehalten))), None));
        let modell = if d.modell.is_empty() { d.adresse.clone() } else { d.modell.clone() };
        z.push(b.zeile_mit(None, t("Name und Standort"), modell, b.knoepfe(vec![b.knopf("Umbenennen", Message::Oeffnen(Dialog::DruckerName { kennung: k(d), name: d.name.clone(), ort: d.ort.clone() })), b.gefahr("Entfernen", Message::Oeffnen(Dialog::DruckerWeg { kennung: k(d), name: d.name.clone() }))]), None)); b.karte(z)
    }
    fn tintenzeile<'a>(&self, b: Bau, i: &'a Tinte) -> El<'a> {
        let f = b.f; let c = i.farbe.map_or(f.akzent, |[r, g, bl]| deck(Color::from_rgb8(r, g, bl), f.da)); let leer = i.wenig();
        // Schwarz auf dunklem und Gelb auf hellem Grund brauchen einen Rand
        let balken = container(iced::widget::progress_bar(0.0..=100.0, i.stand as f32).girth(12).style(move |_| iced::widget::progress_bar::Style { background: stil::misch(f.linie, f.matt, 0.1).into(), bar: c.into(), border: iced::Border { radius: 6.0.into(), color: deck(f.matt, 0.55), width: 1.0 } })).width(if b.schmal { 110.0 } else { 170.0 });
        let zahl = text(format!("{} %", i.stand)).size(stil::px(14.0)).color(if leer { f.gefahr } else { f.text }); b.zeile_mit(None, i.farbname().map(|n| t(n)).unwrap_or(i.name.as_str()), if leer { t("Bald ersetzen") } else { "" }, row![balken, container(zahl).width(54).align_right(54)].spacing(12).align_y(Center), None)
    }
    fn neue_drucker<'a>(&'a self, b: Bau, anbieten: bool) -> El<'a> {
        let sucht = self.warten.iter().any(|w| w == "druckersuche"); let mut z: Vec<El> = vec![];
        for f in self.druckfunde.iter().flatten() { let laeuft = self.warten.contains(&f.adresse); let weg = if laeuft { t("Wird eingerichtet …") } else if f.usb { t("Am USB-Anschluss") } else { t("Im Netzwerk") }; z.push(b.zeile_mit(Some(zeichen::DRUCKER), f.name.as_str(), if f.modell.is_empty() || f.modell == f.name { weg.to_string() } else { format!("{} · {weg}", f.modell) }, b.haupt("Einrichten", (!laeuft).then(|| Message::Tat(Tat::DruckerNeu(f.clone(), None)))), None)) }
        if sucht { z.push(b.zeile_mit(Some(zeichen::LUPE), t("Suche läuft …"), t("Der Drucker muss eingeschaltet und verbunden sein"), space(), None)) }
        else { let nichts = self.druckfunde.as_ref().is_some_and(|v| v.is_empty()); z.push(b.zeile_mit(Some(zeichen::LUPE), if nichts { t("Kein weiterer Drucker gefunden") } else { t("Drucker nicht dabei?") }, t("Der Drucker muss eingeschaltet und verbunden sein"), b.knopf("Neu suchen", Message::Tat(Tat::DruckerSuchen)), None)) }
        z.push(b.zeile("Mit Adresse hinzufügen", t("Für Netzwerkdrucker, die sich nicht melden"), b.knopf("Adresse eingeben", Message::Oeffnen(Dialog::DruckerNeu { fund: None, adresse: String::new(), treiber: None }))));
        z.push(b.zeile("Neue Drucker anbieten", t("Mitteilung, wenn ein Drucker im Netzwerk oder am USB-Anschluss noch nicht eingerichtet ist"), b.schalter(anbieten, Message::Tat(Tat::DruckerAnbieten(!anbieten))))); column![b.ueberschrift("Drucker hinzufügen"), b.karte(z)].spacing(8).into()
    }

    /// Titel, Inhalt und Knöpfe der Dialoge zu Druckern
    pub(crate) fn druckdialog<'a>(&'a self, d: &'a Dialog, b: Bau) -> Option<(String, El<'a>, Vec<El<'a>>)> {
        let f = b.f; let zu = || b.knopf("Abbrechen", Message::DialogZu); let feld = |i: usize, name: &'static str, w: &'a str, platz: &'static str| -> El<'a> { let e = text_input(platz, w).on_input(move |s| Message::Eingabe(i, Geheim(s))).on_submit(Message::DialogOk).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); column![b.matt(t(name), 13.0), if i == 0 { e.id(EINGABE) } else { e }].spacing(5).into() };
        Some(match d {
            Dialog::DruckerName { name, ort, .. } => (t("Drucker umbenennen").into(), column![feld(0, "Name", name, ""), feld(1, "Standort", ort, "")].spacing(14).into(), vec![zu(), b.haupt("Umbenennen", (!name.trim().is_empty()).then_some(Message::DialogOk))]),
            Dialog::DruckerWeg { name, .. } => (tf("Drucker „{n}“ entfernen?", &[("{n}", name)]), b.matt(t("Wartende Aufträge gehen verloren. Der Drucker lässt sich jederzeit neu einrichten."), 14.5).into(), vec![zu(), b.gefahr("Entfernen", Message::DialogOk)]),
            Dialog::DruckerNeu { fund, adresse, treiber } => {
                let gut = fund.is_some() && treiber.is_some() || fund.is_none() && crate::dienste::drucker::adresse(adresse).is_some(); let oben: El = match fund { Some(x) => b.matt(tf("Für „{n}“ gibt es keinen eindeutigen Treiber. Bitte das Modell oder ein ähnliches wählen.", &[("{n}", &x.name)]), 14.5).into(), None => feld(0, "Adresse des Druckers", adresse, "192.168.1.50") };
                let liest = self.warten.iter().any(|w| w == "treiber"); let name = match treiber { Some(k) => self.treiber.iter().find(|x| x.0 == *k).map_or(k.clone(), |x| x.1.clone()), None if liest => t("Liste wird gelesen …").into(), None if fund.is_some() => t(if self.treiber.is_empty() { "Keine Treiber gefunden" } else { "Auswählen" }).into(), None => t("Automatisch (empfohlen)").into() };
                let unten: El = column![b.matt(t("Treiber"), 13.0), Row::new().push(b.wahl_breit(Feld::Treiber, name))].spacing(5).into(); let mut s = column![oben, unten].spacing(16); if fund.is_none() { s = s.push(b.matt(t("Die Adresse steht im Menü des Druckers oder auf seiner Statusseite."), 13.0)) }
                (t("Drucker hinzufügen").into(), s.width(Fill).into(), vec![zu(), b.haupt("Einrichten", gut.then_some(Message::DialogOk))]) }
            _ => return None,
        })
    }
}
