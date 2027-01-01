// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Einträge der Rechtsklick-Menüs (Entwurf 11). Was hier nicht wirkt, erscheint nicht.
use crate::{aktion::{Aktion as A, Tischtun as T}, baukasten::zeichen as zei, daten::*, wayland::Schale, zustand::*};
use kern::{apps::Gruppe, t, tf};
use std::path::{Path, PathBuf};
use wayland_client::protocol::wl_output::WlOutput;

fn befehl(v: &[&str]) -> A { A::Befehl(v.iter().map(|s| s.to_string()).collect()) }
/// Eine Dateiaktion, die Dolphin und der Desktop gemeinsam haben
pub fn aktion(name: &str, v: &[PathBuf]) -> A { A::Befehl(["suissetux-aktion", name].into_iter().map(String::from).chain(v.iter().map(|p| p.to_string_lossy().into_owned())).collect()) }
/// Doppelte Trennlinien und solche am Rand fallen weg
pub fn ordnen(mut v: Vec<Punkt>) -> Vec<Punkt> { v.dedup_by(|b, a| a.trenner && b.trenner); if v.first().is_some_and(|p| p.trenner) { v.remove(0); } if v.last().is_some_and(|p| p.trenner) { v.pop(); } v }
/// Menü aus dem Infobereich
pub fn infopunkte(id: &str, m: &[MenuePunkt]) -> Vec<Punkt> {
    ordnen(m.iter().map(|p| if p.trenner { Punkt::trenner() } else { Punkt { aktiv: p.aktiv, gewaehlt: p.haken == Some(true), kinder: infopunkte(id, &p.unter), ..Punkt::neu(p.text.clone(), "", A::InfoPunkt(id.into(), p.id)) } }).collect())
}
/// Anordnen auf dem Bildschirm, über die Kürzel von KWin
pub const KACHELN: [(&str, &str, &str); 6] = [("Linke Hälfte", "Window Quick Tile Left", "M4 5h16v14H4zM12 5v14"), ("Rechte Hälfte", "Window Quick Tile Right", "M4 5h16v14H4zM12 5v14"), ("Oben links", "Window Quick Tile Top Left", "M4 5h16v14H4zM12 5v7M4 12h8"), ("Oben rechts", "Window Quick Tile Top Right", "M4 5h16v14H4zM12 5v7M12 12h8"), ("Unten links", "Window Quick Tile Bottom Left", "M4 5h16v14H4zM12 12v7M4 12h8"), ("Unten rechts", "Window Quick Tile Bottom Right", "M4 5h16v14H4zM12 12v7M12 12h8")];
impl Schale {
    /// Eintrag für eine App, wenn sie installiert ist
    fn wenn_da(&self, id: &str, text: &'static str, zeichen: &'static str, kuerzel: &'static str) -> Option<Punkt> { self.z.app(id).map(|_| Punkt::neu(t(text), zeichen, A::Starten(id.into(), None)).taste(kuerzel)) }
    /// Seite „Programme“ in Sui-Systeminfo: was läuft, was bremst, und Beenden
    fn programme(&self) -> Option<Punkt> { self.z.app("suisysteminfo").map(|_| Punkt::neu(t("Laufende Programme"), zei::LISTE, befehl(&["suisysteminfo", "programme"])).taste("Strg+Umschalt+Esc")) }
    /// Weg zurück nach einem missglückten Update: auf Btrfs die früheren Stände, sonst Timeshift
    fn zurueck(&self) -> Option<Punkt> { if std::path::Path::new("/run/suissetux/staende.json").exists() { self.z.app("suieinstellungen").map(|_| Punkt::neu(t("Wiederherstellung"), zei::UHR, befehl(&["suieinstellungen", "wiederherstellung"]))) } else { self.wenn_da("timeshift-gtk", "Sicherung mit Timeshift", zei::UHR, "") } }
    /// Seite in Sui-Systeminfo, wenn es installiert ist
    fn systeminfo(&self, text: &'static str, seite: &str) -> Option<Punkt> { self.z.app("suisysteminfo").map(|_| Punkt::neu(t(text), zei::PULS, befehl(&["suisysteminfo", seite]))) }
    fn anheften(&self, id: &str) -> Punkt { let an = self.z.einst.leiste.iter().any(|x| x == id); Punkt::neu(t(if an { "Von der Leiste lösen" } else { "An die Leiste anheften" }), zei::NADEL, A::LeisteAnheften(id.into(), !an)) }
    /// „Deinstallieren“, wenn das ohne Gefahr geht. Sui-Software fragt nach, entfernt und räumt alle Symbole weg.
    fn deinstallieren(&self, id: &str) -> Option<Punkt> { (self.z.app("suisoftware").is_some() && kern::entfernbar::art(id).is_some()).then(|| Punkt::neu(t("Deinstallieren"), zei::TONNE, befehl(&["suisoftware", "--entfernen", id])).rot()) }
    /// App in der Taskleiste
    pub fn leistenmenue(&self, id: &str) -> Vec<Punkt> {
        let Some(l) = self.z.leiste().into_iter().find(|l| l.id == id) else { return vec![] }; let mut p = vec![]; let app = self.z.app(id);
        if let Some(a) = app {
            let prog = a.befehl(&a.exec, &[]).into_iter().find(|b| !matches!(b.as_str(), "env" | "flatpak") && !b.contains('=')).map(|b| b.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_default();
            let v: Vec<Punkt> = self.z.zuletzt.iter().filter(|e| !prog.is_empty() && e.apps.contains(&prog)).take(5).map(|e| Punkt::neu(e.pfad.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), "", A::MitApp(id.into(), e.pfad.clone())).bild(dateisymbol(&e.pfad).into())).collect(); if !v.is_empty() { p.push(Punkt::titel(t("Zuletzt geöffnet"))); p.extend(v); p.push(Punkt::trenner()) }
        }
        if l.fenster.len() > 1 { p.push(Punkt::titel(t("Fenster"))); for f in l.fenster.iter().filter_map(|u| self.z.fenster.iter().find(|f| &f.uuid == u)).take(10) { p.push(Punkt::neu(f.titel.clone(), "", A::FensterZeigen(f.uuid.clone())).wahl(f.aktiv)) } p.push(Punkt::trenner()) }
        if let Some(a) = app {
            let neu = a.aktionen.iter().position(ist_neues_fenster); p.push(Punkt::neu(t(if l.fenster.is_empty() { "Öffnen" } else { "Neues Fenster" }), zei::PLUS, A::NeuesFenster(id.into())));
            for (i, x) in a.aktionen.iter().enumerate().filter(|(i, _)| Some(*i) != neu).take(6) { p.push(Punkt::neu(x.name.clone(), zei::FUNKE, A::Starten(id.into(), Some(i)))) } p.push(self.anheften(id)); p.push(Punkt::neu(t("Name und Symbol ändern …"), zei::STELLEN, A::Programm(Some(id.into())))); if self.z.app("suieinstellungen").is_some() { p.push(Punkt::neu(t("App-Einstellungen"), zei::REGLER, befehl(&["suieinstellungen", "apps"]))) } p.extend(self.deinstallieren(id)); p.push(Punkt::trenner())
        }
        if l.fenster.len() == 1 { p.push(Punkt::neu(t("Minimieren"), zei::MINUS, A::FensterMini(l.fenster[0].clone()))) }
        if !l.fenster.is_empty() { p.push(Punkt::neu(t(if l.fenster.len() > 1 { "Alle Fenster schliessen" } else { "Fenster schliessen" }), zei::ZU, A::FensterZu(l.fenster.join(" ")))) } ordnen(p)
    }
    /// Was in der Taskleiste keinen Platz mehr hat: je App ihr gewohntes Menü
    pub fn restmenue(&self, ids: &[String]) -> Vec<Punkt> { self.z.leiste().into_iter().filter(|l| ids.contains(&l.id)).map(|l| match l.fenster.as_slice() { [] => Punkt::neu(l.name.clone(), "", A::Starten(l.id.clone(), None)), [u] => Punkt::neu(l.name.clone(), "", A::FensterZeigen(u.clone())), _ => Punkt::mit(l.name.clone(), "", self.leistenmenue(&l.id)) }.bild(l.symbol.clone()).wahl(l.aktiv)).collect() }
    /// App im Startmenü
    pub fn startmenue(&self, id: &str) -> Vec<Punkt> {
        let Some(a) = self.z.app(id) else { return vec![] }; let mut p = vec![Punkt::neu(t("Öffnen"), zei::AUF, A::Starten(id.into(), None)).fett()]; for (i, x) in a.aktionen.iter().enumerate().take(6) { p.push(Punkt::neu(x.name.clone(), zei::FUNKE, A::Starten(id.into(), Some(i)))) } p.push(Punkt::trenner());
        let an = self.z.einst.start.iter().any(|x| x == id); p.push(Punkt::neu(t(if an { "Von Start lösen" } else { "An Start anheften" }), zei::NADEL, A::StartAnheften(id.into(), !an))); p.push(self.anheften(id)); p.push(Punkt::neu(t("Auf den Desktop"), zei::MONITOR, A::AufDesktop(id.into()))); p.push(Punkt::trenner());
        p.push(Punkt::mit(t("In Kategorie verschieben"), zei::ORDNER, self.kategoriewahl(id))); p.push(Punkt::neu(t("Programm bearbeiten …"), zei::STELLEN, A::Programm(Some(id.into())))); p.push(Punkt::trenner()); p.extend(self.deinstallieren(id)); ordnen(p)
    }
    pub fn kategoriewahl(&self, id: &str) -> Vec<Punkt> { let jetzt = self.z.app(id).map(|a| a.gruppe()); self.z.gruppen().into_iter().map(|g| { let da = Some(g) == jetzt; Punkt::neu(self.z.gruppenname(g), "", if da { A::Zu } else { A::Verschieben(id.into(), g) }).wahl(da) }).collect() }
    pub fn kategoriemenue(&self, g: Gruppe) -> Vec<Punkt> {
        let v = self.z.kategorien(); let n = v.iter().position(|k| k.gruppe == g).unwrap_or(0); let mut p = vec![Punkt::neu(t("Öffnen"), zei::AUF, A::Ordner(Some(g))).fett(), Punkt::trenner()];
        if n > 0 { p.push(Punkt::neu(t("Nach vorne verschieben"), zei::LINKS, A::KategorieSchieben(g, -1))) } if n + 1 < v.len() { p.push(Punkt::neu(t("Nach hinten verschieben"), zei::RECHTS, A::KategorieSchieben(g, 1))) }
        p.extend([Punkt::neu(t("Umbenennen …"), zei::NAME, A::KategorieName(g)), Punkt::neu(t("Ausblenden"), zei::AUGE_ZU, A::KategorieZeigen(g, false)), Punkt::trenner(), Punkt::neu(t("Programme bearbeiten …"), zei::STELLEN, A::Einrichten(Some(Reiter::Programme))), Punkt::neu(t("Kategorien einrichten …"), zei::REGLER, A::Einrichten(Some(Reiter::Kategorien)))]); p
    }
    pub fn ortmenue(&self, a: &str) -> Vec<Punkt> {
        let mut p = vec![Punkt::neu(t("Öffnen"), zei::AUF, A::OrtOeffnen(a.into())).fett()]; let pfad = kern::zuletzt::pfad_aus_adresse(a);
        if let Some(d) = &pfad { p.push(Punkt::neu(t("Terminal hier öffnen"), zei::TERMINAL, terminal(d))); p.push(Punkt::neu(t("Pfad kopieren"), zei::KOPIE, A::Kopieren(d.to_string_lossy().into_owned()))); if kern::orte::laufwerke().iter().any(|l| l.adresse == a) { p.push(Punkt::neu(t("Sicher auswerfen"), zei::AUSWERFEN, A::Auswerfen(d.clone()))); p.extend(self.systeminfo("Angaben zum Laufwerk", "laufwerke")) } }
        p.push(Punkt::trenner()); let eigen = self.z.einst.menue.eigene_orte.iter().position(|o| o.adresse == a); p.push(match eigen { Some(i) => Punkt::neu(t("Entfernen"), zei::TONNE, A::OrtWeg(i)), None => Punkt::neu(t("Ausblenden"), zei::AUGE_ZU, A::Um(crate::aktion::Schalter::Ort(a.into()))) }); p.push(Punkt::neu(t("Orte einrichten …"), zei::REGLER, A::Einrichten(Some(Reiter::Orte)))); p
    }
    /// Rechtsklick auf den Startknopf
    pub fn startknopfmenue(&self) -> Vec<Punkt> {
        let mut p: Vec<Punkt> = [self.wenn_da("suieinstellungen", "Einstellungen", zei::REGLER, "Win+I"), self.wenn_da("org.kde.dolphin", "Dateien", zei::ORDNER, "Win+E"), self.wenn_da("org.kde.konsole", "Terminal", zei::TERMINAL, ""), Some(Punkt::neu(t("Suchen"), zei::SUCHE, A::Start).taste("Win+S")), Some(Punkt::trenner()),
            self.wenn_da("suisysteminfo", "Sui-Systeminfo", zei::PULS, ""), self.programme(), self.wenn_da("org.gnome.DiskUtility", "Laufwerke", zei::LAUFWERK, ""),
            self.z.app("suisoftware").map(|_| Punkt::neu(t("Updates"), zei::RUNTER, befehl(&["suisoftware", "--updates"]))), self.zurueck(), Some(Punkt::trenner()), Some(Punkt::neu(t("Programme bearbeiten …"), zei::STELLEN, A::Einrichten(Some(Reiter::Programme)))), Some(Punkt::neu(t("Startmenü einrichten"), zei::RASTER, A::Einrichten(Some(Reiter::Darstellung)))), Some(Punkt::trenner())].into_iter().flatten().collect();
        let mut k = vec![Punkt::neu(t("Sperren"), zei::SCHLOSS, A::Sperren).taste("Win+L"), Punkt::neu(t("Abmelden"), zei::ABMELDEN, A::Fragen(Ende::Abmelden))]; let kann = self.z.kann;
        if kann.standby { k.push(Punkt::neu(t("Standby"), zei::MOND, A::Standby)) } if kann.ruhezustand { k.push(Punkt::neu(t("Ruhezustand"), zei::RUHEZUSTAND, A::Ruhezustand)) } if kann.neustart { k.push(Punkt::neu(t("Neu starten"), zei::NEU, A::Fragen(Ende::Neustart))) } if kann.aus { k.push(Punkt::neu(t("Herunterfahren"), zei::AUS, A::Fragen(Ende::Aus))) }
        p.push(Punkt::mit(t("Herunterfahren"), zei::AUS, k)); ordnen(p)
    }
    /// Freie Stelle der Taskleiste
    pub fn leermenue(&self) -> Vec<Punkt> {
        let mut p: Vec<Punkt> = [self.programme(), self.fenster_verw.as_ref().map(|_| Punkt::neu(t("Desktop anzeigen"), zei::BILD, A::DesktopZeigen)), Some(Punkt::neu(t("Zwischenablage"), zei::EINFUEGEN, A::Ablage).taste("Windows-Taste+V")), Some(Punkt::neu(t("Aktualisieren"), zei::NEU, A::Tisch(T::Neu))), Some(Punkt::trenner()), Some(Punkt::neu(t("Startmenü einrichten"), zei::RASTER, A::Einrichten(Some(Reiter::Darstellung))))].into_iter().flatten().collect();
        if self.z.app("suieinstellungen").is_some() { p.push(Punkt::neu(t("Taskleiste einrichten"), zei::REGLER, befehl(&["suieinstellungen", "taskleiste"]))) } ordnen(p)
    }
    /// Freie Stelle auf dem Desktop
    pub fn tischmenue(&self) -> Vec<Punkt> {
        use kern::einstellungen::{Sortierung as So, Symbolgroesse as Gr}; let e = &self.z.einst.desktop; let g = |n, w| Punkt::neu(t(n), "", A::Tisch(T::Groesse(w))).wahl(e.groesse == w); let s = |n, w| Punkt::neu(t(n), "", A::Tisch(T::Sortieren(w))).wahl(e.sortierung == w); let mut p = vec![];
        p.push(Punkt::mit(t("Ansicht"), zei::RASTER, vec![g("Grosse Symbole", Gr::Gross), g("Mittlere Symbole", Gr::Mittel), g("Kleine Symbole", Gr::Klein), Punkt::trenner(), Punkt::neu(t("Automatisch anordnen"), "", A::Tisch(T::Anordnen)).wahl(e.anordnen), Punkt::neu(t("Symbole anzeigen"), "", A::Tisch(T::Zeigen)).wahl(e.symbole), Punkt { aktiv: e.symbole, ..Punkt::neu(t("Arbeitsplatz"), "", A::Tisch(T::Rechner)) }.wahl(e.arbeitsplatz), Punkt { aktiv: e.symbole, ..Punkt::neu(t("Persönlicher Ordner"), "", A::Tisch(T::Heim)) }.wahl(e.heim)]));
        if e.symbole { p.push(Punkt::mit(t("Sortieren nach"), zei::SORTIEREN, vec![s("Name", So::Name), s("Grösse", So::Groesse), s("Typ", So::Typ), s("Änderungsdatum", So::Datum)])) } p.push(Punkt::neu(t("Aktualisieren"), zei::NEU, A::Tisch(T::Neu)).taste("F5")); p.push(Punkt::trenner());
        if let Some(o) = kern::schreibtisch::ordner() {
            let mut k = vec![Punkt::neu(t("Ordner"), "", A::Dateien(Dateitun::Neu("ordner".into(), o.clone()))).bild("folder".into()), Punkt::trenner()]; k.extend(self.z.tisch.vorlagen.iter().map(|(n, p)| Punkt::neu(n.clone(), "", A::Dateien(Dateitun::Neu(p.clone(), o.clone()))).bild(dateisymbol(Path::new(p)).into()))); k.push(Punkt::trenner()); k.push(Punkt::neu(t("Verknüpfung …"), "", A::Dateien(Dateitun::VerknuepfungWaehlen(o.clone()))).bild("emblem-symbolic-link".into()));
            p.push(Punkt::mit(t("Neu"), zei::PLUS, ordnen(k))); p.push(Punkt { aktiv: self.dateien_da(), ..Punkt::neu(t("Einfügen"), zei::EINFUEGEN, A::Tisch(T::Einfuegen)) }.taste("Strg+V")); if self.kann_rueck() { p.push(Punkt::neu(t("Rückgängig"), zei::ZURUECK, A::Tisch(T::Rueck)).taste("Strg+Z")) } p.push(Punkt::trenner());
        }
        if self.z.app("suieinstellungen").is_some() { p.push(Punkt::neu(t("Anzeige"), zei::MONITOR, befehl(&["suieinstellungen", "bildschirm"]))); p.push(Punkt::neu(t("Hintergrund und Farben"), zei::PINSEL, befehl(&["suieinstellungen", "aussehen"]))) } if self.z.app("org.kde.konsole").is_some() { p.push(Punkt::neu(t("Terminal öffnen"), zei::TERMINAL, terminal(&kern::schreibtisch::ordner().unwrap_or_else(kern::heim_ordner)))) } ordnen(p)
    }
    pub fn korbmenue(&self) -> Vec<Punkt> { let voll = self.z.tisch.voll; vec![Punkt::neu(t("Öffnen"), zei::AUF, A::Tisch(T::Oeffnen)).fett(), Punkt { aktiv: voll, ..Punkt::neu(t("Alles wiederherstellen"), zei::ZURUECK, A::Dateien(Dateitun::KorbZurueck)) }, Punkt::trenner(), Punkt { aktiv: voll, ..Punkt::neu(t("Papierkorb leeren …"), zei::TONNE, A::Fragen(Ende::Papierkorb)) }.rot()] }
    /// Arbeitsplatz und persönlicher Ordner
    pub fn festmenue(&self, e: &kern::schreibtisch::Eintrag) -> Vec<Punkt> {
        let rechner = e.art == kern::schreibtisch::Art::Rechner; let mut p = vec![Punkt::neu(t("Öffnen"), zei::AUF, A::Tisch(T::Oeffnen)).fett()];
        if !rechner && self.z.app("org.kde.konsole").is_some() { p.push(Punkt::neu(t("Terminal öffnen"), zei::TERMINAL, terminal(&e.pfad))) } p.push(Punkt::trenner()); p.push(Punkt::neu(t("Vom Desktop entfernen"), zei::MINUS, A::Tisch(if rechner { T::Rechner } else { T::Heim }))); p.push(Punkt::trenner());
        if !rechner { p.push(Punkt::neu(t("Eigenschaften"), zei::INFO, eigenschaften(&e.pfad))) } else { p.extend(self.systeminfo("Sui-Systeminfo", "uebersicht")); if self.z.app("suieinstellungen").is_some() { p.push(Punkt::neu(t("Über diesen PC"), zei::INFO, befehl(&["suieinstellungen", "info"]))) } } ordnen(p)
    }
    pub fn laufwerkmenue(&self, e: &kern::schreibtisch::Eintrag) -> Vec<Punkt> {
        let mut p = vec![Punkt::neu(t("Öffnen"), zei::AUF, A::Tisch(T::Oeffnen)).fett(), Punkt::neu(t("Sicher auswerfen"), zei::AUSWERFEN, A::Auswerfen(e.pfad.clone())), Punkt::trenner()];
        // Formatieren übernimmt „Laufwerke“, das selbst nochmals nachfragt
        if self.z.app("org.gnome.DiskUtility").is_some() && let Some(g) = kern::orte::geraet(&e.pfad) { p.push(Punkt::neu(t("Formatieren …"), zei::LAUFWERK, befehl(&["gnome-disks", "--block-device", &g, "--format-device"])).rot()) } p.extend(self.systeminfo("Angaben zum Laufwerk", "laufwerke")); p.push(Punkt::neu(t("Eigenschaften"), zei::INFO, eigenschaften(&e.pfad))); p
    }
    /// Laufwerk in der Leiste: öffnen und sicher auswerfen. Ohne Kennung alle, die in der Leiste keinen Platz mehr haben.
    pub fn stickmenue(&self, kennung: &str) -> Vec<Punkt> {
        let mut p = vec![]; let alle: Vec<_> = self.z.sticks.iter().filter(|s| s.zeigen()).collect(); let v: Vec<_> = if kennung.is_empty() { alle.into_iter().skip(crate::ansicht::leiste::laufwerkszahl(&self.z)).collect() } else { alle.into_iter().filter(|s| s.kennung == kennung).collect() };
        for s in v {
            if !p.is_empty() { p.push(Punkt::trenner()) } p.push(Punkt::titel(s.name.clone()));
            if s.orte.len() < 2 { p.push(Punkt::neu(t(if s.orte.is_empty() { "Entsperren und öffnen" } else { "Öffnen" }), zei::AUF, A::Befehl(s.oeffnen())).fett()) }
            else { for (n, o) in &s.orte { p.push(Punkt::neu(tf("„{}“ öffnen", n), zei::AUF, befehl(&["dolphin", &o.to_string_lossy()]))) } }
            p.push(Punkt::neu(t(if s.aussen { "Sicher auswerfen" } else { "Aushängen" }), zei::AUSWERFEN, A::AuswerfenGeraet(s.kennung.clone())))
        } p
    }
    /// Dateien aus einer anderen App auf dem Desktop losgelassen
    pub fn ablegemenue(&self, u: Vec<String>, nach: PathBuf) -> Vec<Punkt> {
        let k = ablageart(&u); let verschieben = Punkt::neu(t("Hierher verschieben"), zei::AUF, A::Dateien(Dateitun::Verschieben(u.clone(), nach.clone()))); let kopieren = Punkt::neu(t("Hierher kopieren"), zei::KOPIE, A::Dateien(Dateitun::Kopieren(u.clone(), nach.clone()))); let verknuepfen = Punkt::neu(t("Hierher verknüpfen"), zei::KETTE, A::Dateien(Dateitun::Verknuepfen(u, nach)));
        let mut p = match k { Ablageweise::Normal => vec![verschieben, kopieren, verknuepfen], Ablageweise::Netz => vec![verknuepfen, kopieren, verschieben], Ablageweise::Fest => vec![verknuepfen, kopieren], Ablageweise::NurVerweis => vec![verknuepfen] }; p[0].fett = true; p.extend([Punkt::trenner(), Punkt::neu(t("Abbrechen"), zei::ZU, A::Zu)]); p
    }
    /// Verbundene Handys als Ziel für diese Dateien; Ordner nehmen sie nicht an
    fn handys_fuer(&self, v: &[PathBuf]) -> Vec<Punkt> { if v.is_empty() || !v.iter().all(|p| p.is_file()) { return vec![] } self.z.handys.iter().filter(|h| h.teilen).map(|h| Punkt::neu(tf("An „{}“ senden", &h.name), zei::HANDY, A::HandyTun(h.kennung.clone(), Handytat::Senden(v.to_vec())))).collect() }
    fn teilmenue_aus(&self, v: &[PathBuf], kann: &[String]) -> Vec<Punkt> {
        let ja = |k: &str| kann.iter().any(|x| x == k); let mut p = vec![]; if ja("email") { p.push(Punkt::neu(t("Per E-Mail senden"), zei::BRIEF, aktion("email", v))) } p.extend(self.handys_fuer(v)); if ja("nextcloud") { p.push(Punkt::neu(t("Mit Nextcloud teilen"), zei::TEILEN, aktion("nextcloud", v))) } p
    }
    /// Auswahl hinter „Teilen“, wenn es mehr als ein Ziel gibt
    pub fn teilmenue(&self, v: Vec<PathBuf>) -> Vec<Punkt> { let mut p = vec![Punkt::titel(t("Teilen"))]; p.extend(self.teilmenue_aus(&v, &self.teilbar)); p }
    fn tischdatei(&mut self, v: Vec<PathBuf>, kann: Vec<String>, o: &WlOutput, ort: (f32, f32)) {
        self.teilbar = kann.clone(); let ja = |k: &str| kann.iter().any(|x| x == k); let Some(d) = v.first().cloned() else { return }; let eins = v.len() == 1; let ordner = v.iter().all(|p| p.is_dir()); let start = eins && d.extension().is_some_and(|e| e == "desktop"); let da = |k: &str, n: &'static str, z: &'static str| ja(k).then(|| Punkt::neu(t(n), z, aktion(k, &v)));
        let tu = |n: &'static str, z: &'static str, a| Punkt::neu(t(n), z, A::Tisch(a)); let schnell = vec![tu("Ausschneiden", zei::SCHERE, T::Ausschneiden), tu("Kopieren", zei::KOPIE, T::Kopieren), Punkt { aktiv: eins, ..tu("Umbenennen", zei::NAME, T::Umbenennen) }, { let p = self.teilmenue_aus(&v, &kann); Punkt { aktiv: !p.is_empty(), ..Punkt::neu(t("Teilen"), zei::TEILEN, if let [einziger] = &p[..] { einziger.aktion.clone() } else { A::Teilen(v.clone()) }) } }, tu("Löschen", zei::TONNE, T::Weg).rot()];
        let mut p = vec![Some(tu("Öffnen", zei::AUF, T::Oeffnen).fett())];
        if ordner { if eins { p.push(Some(Punkt::neu(t("In neuem Fenster öffnen"), zei::FENSTER, befehl(&["dolphin", "--new-window", &d.to_string_lossy()])))) } }
        else if !start { let arten: Vec<String> = v.iter().map(|p| kern::arten::art(p)).collect(); let a: Vec<Punkt> = kern::arten::apps_fuer(&self.z.apps, &arten).into_iter().take(9).map(|a| Punkt::neu(a.name.clone(), "", A::Befehl(a.befehl(&a.exec, &v.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>()))).bild(symbol(a))).collect(); if !a.is_empty() { p.push(Some(Punkt::mit(t("Öffnen mit"), zei::MIT, a))) } }
        p.push(da("drucken", "Drucken", zei::DRUCKER)); p.push(Some(Punkt::trenner())); p.push(da("hintergrund", "Als Hintergrund festlegen", zei::BILD)); p.push(da("drehen", "Nach rechts drehen", zei::DREHEN)); p.push(Some(Punkt::trenner()));
        if ordner && eins { p.push(Some(Punkt::neu(t("An Seitenleiste anheften"), zei::NADEL, A::Dateien(Dateitun::Seitenleiste(d.clone()))))) } p.push(da("auspacken", "Hier entpacken", zei::ENTPACK)); p.push(da("entpacken-nach", "Entpacken nach …", zei::ENTPACK));
        let z: Vec<Punkt> = [("zip", "Als ZIP", zei::ZIP), ("7z", "Als 7z", zei::ZIP), ("zip-passwort", "Als ZIP mit Passwort …", zei::SCHLOSS)].into_iter().filter_map(|(k, n, z)| da(k, n, z)).collect(); if !z.is_empty() { p.push(Some(Punkt::mit(t("Komprimieren"), zei::ZIP, z))) }
        if ordner { p.push(da("terminal", "Terminal hier öffnen", zei::TERMINAL)) } p.push(Some(Punkt::neu(t("Pfad kopieren"), zei::KOPIE, A::Kopieren(v.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n"))))); p.push(da("verknuepfen", "Verknüpfung erstellen", zei::KETTE)); if !start { p.push(da("pruefsumme", "Prüfsumme anzeigen", zei::SUMME)) } for h in self.handys_fuer(&v) { p.push(Some(h)) } p.push(da("nextcloud", "Mit Nextcloud teilen", zei::TEILEN)); p.push(da("eset", "Mit ESET prüfen", zei::SCHLOSS)); p.push(Some(Punkt::trenner()));
        if eins { p.push(Some(Punkt::neu(t("Eigenschaften"), zei::INFO, eigenschaften(&d)).taste("Alt+Enter"))) } p.push(Some(Punkt::trenner())); p.push(da("deinstallieren", "Deinstallieren", zei::TONNE).map(Punkt::rot)); let p = ordnen(p.into_iter().flatten().collect()); self.kontext_mit(schnell, p, o, ort)
    }
    /// Zuerst fragen, was mit den Dateien geht; das Menü öffnet mit der Antwort
    pub fn dateimenue(&mut self, v: Vec<PathBuf>, o: &WlOutput, ort: (f32, f32), tisch: bool) { self.nr += 1; self.dateimenue = Some((self.nr, v.clone(), o.clone(), ort, tisch)); self.dienste.tun(Befehl::DateiKann(self.nr, v)) }
    pub fn datei_kann(&mut self, nr: u64, kann: Vec<String>) {
        if self.dateimenue.as_ref().is_none_or(|d| d.0 != nr) { return } let Some((_, v, o, ort, tisch)) = self.dateimenue.take() else { return }; if tisch { return self.tischdatei(v, kann, &o, ort) } let Some(d) = v.first() else { return }; let ja = |k: &str| kann.iter().any(|x| x == k);
        let mut p = vec![Punkt::neu(t("Öffnen"), zei::AUF, A::Oeffnen(d.clone())).fett()]; if ja("drucken") { p.push(Punkt::neu(t("Drucken"), zei::DRUCKER, aktion("drucken", &v))) } if let Some(e) = d.parent() { p.push(Punkt::neu(t("Ordner öffnen"), zei::ORDNER, befehl(&["dolphin", "--select", &d.to_string_lossy()]))); let _ = e; } p.push(Punkt::neu(t("Pfad kopieren"), zei::KOPIE, A::Kopieren(d.to_string_lossy().into_owned()))); self.kontext(p, &o, ort)
    }
    pub fn titelmenue(&mut self, titel: &str, x: f32, y: f32) {
        let u = self.z.fenster.iter().filter(|f| f.titel == titel && !f.minimiert).max_by_key(|f| f.aktiv).map(|f| f.uuid.clone()); let Some(p) = u.map(|u| self.fenstermenue(&u)).filter(|p| !p.is_empty()) else { return };
        let o = self.ausgaben.outputs().find_map(|o| { let i = self.ausgaben.info(&o)?; let ((ox, oy), (b, h)) = (i.logical_position?, i.logical_size?); let (lx, ly) = (x - ox as f32, y - oy as f32); (lx >= 0.0 && ly >= 0.0 && lx < b as f32 && ly < h as f32).then_some((o, { let t = self.z.einst.text(); (lx / t, ly / t) })) });
        if let Some((o, ort)) = o { self.zu(); self.kontext(p, &o, ort) }
    }
    /// Titelleiste eines Fensters
    pub fn fenstermenue(&self, u: &str) -> Vec<Punkt> {
        let Some(f) = self.z.fenster.iter().find(|f| f.uuid == u) else { return vec![] }; let u = || f.uuid.clone(); let mut p = vec![Punkt::neu(t("Minimieren"), zei::MINUS, A::FensterMini(u())), Punkt::neu(t(if f.gross { "Verkleinern" } else { "Maximieren" }), zei::MAX, A::FensterBit(u(), 4)), Punkt::mit(t("Anordnen"), zei::HAELFTE, KACHELN.map(|(n, k, d)| Punkt::neu(t(n), d, A::FensterKwin(u(), k))).to_vec()), Punkt::trenner(), Punkt::neu(t("Immer im Vordergrund"), zei::VORNE, A::FensterBit(u(), 0x10)).wahl(f.vorne)];
        if self.ausgaben.outputs().count() > 1 { p.push(Punkt::neu(t("Auf anderen Monitor"), zei::MONITOR, A::FensterKwin(u(), "Window to Next Screen"))) } p.push(Punkt::trenner()); p.push(Punkt { aktiv: f.schliessbar, ..Punkt::neu(t("Schliessen"), zei::ZU, A::FensterZu(u())) }.taste("Alt+F4")); p
    }
}
/// Was sich mit abgelegten Adressen sinnvoll tun lässt
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ablageweise { Normal, /// Aus dem Netz: Der Verweis ist meist gemeint
    Netz, /// Dokumente, Bilder, ganze Laufwerke: nie wegnehmen
    Fest, /// Webseiten, „Netzwerk“, „Arbeitsplatz“
    NurVerweis }
fn ablageart(u: &[String]) -> Ablageweise {
    let art = |a: &String| match kern::zuletzt::pfad_aus_adresse(a) { Some(p) if kern::schreibtisch::dauerhaft(&p).is_some() => Ablageweise::Netz, Some(p) => if kern::schreibtisch::fester_ort(&p) { Ablageweise::Fest } else { Ablageweise::Normal }, None => { let (s, r) = a.split_once(":/").unwrap_or(("", "")); if matches!(s, "http" | "https" | "remote" | "arbeitsplatz") || r.trim_matches('/').split('/').count() < 2 { Ablageweise::NurVerweis } else if s == "smb" && r.trim_matches('/').split('/').count() == 2 { /* eine ganze Freigabe */ Ablageweise::Fest } else { Ablageweise::Netz } } };
    let v: Vec<_> = u.iter().map(art).collect(); [Ablageweise::NurVerweis, Ablageweise::Fest, Ablageweise::Netz].into_iter().find(|k| v.contains(k)).unwrap_or(Ablageweise::Normal)
}
pub fn ist_neues_fenster(a: &kern::apps::Aktion) -> bool { a.exec.contains("new-window") || a.exec.contains("new-tab") }
pub fn eigenschaften(d: &Path) -> A { befehl(&["kioclient", "openProperties", &kern::orte::adresse(d)]) }
pub fn terminal(d: &Path) -> A { A::Befehl(vec!["konsole".into(), "--workdir".into(), d.to_string_lossy().into_owned()]) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn ablegen_richtig_anbieten() { let a = |u: &str| ablageart(&[u.to_string()]); assert_eq!([a("file:///etc/hosts"), a("file:///"), a("smb://nas/Daten/Büro"), a("smb://nas/Daten"), a("smb://nas/"), a("https://x.ch/a/b"), a("remote:/")], [Ablageweise::Normal, Ablageweise::Fest, Ablageweise::Netz, Ablageweise::Fest, Ablageweise::NurVerweis, Ablageweise::NurVerweis, Ablageweise::NurVerweis]); assert_eq!(ablageart(&["file:///etc/hosts".into(), "smb://nas/a/b".into()]), Ablageweise::Netz) }
    #[test] fn trennlinien() {
        let n = |t: &str| MenuePunkt { id: 1, text: t.into(), aktiv: true, trenner: t.is_empty(), haken: None, unter: vec![] };
        let v = infopunkte("x", &[n(""), n("a"), n(""), n(""), n("b"), n("")]); assert_eq!(v.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["a", "", "b"]); assert!(infopunkte("x", &[n("")]).is_empty());
        let v = infopunkte("x", &[MenuePunkt { unter: vec![n("c"), n("")], ..n("a") }]); assert_eq!(v[0].kinder.len(), 1);
    }
}
