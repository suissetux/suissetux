// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die einzelnen Seiten
use crate::{ansicht::{El, block, einzeilig, empfohlen, format_name, hinweis, karten, knopf, luft, punkt, raster, rechte, schild, symbol, txt, ueberschrift, zeichnung, schritt_text}, app::{Laden, Message, Seite, Umfang, Zeile, Zeilenart}, bild, stil::{self, FETT, MITTEL, SCHRIFT, f, sichtbar}, zeichen};
use iced::{Alignment, Length::{Fill, Fixed}, Padding, widget::{Space, button, column, container, image, row, space, stack}};
use kern::{auftrag::{CLAUDE, Grund}, auswahl, katalog::{App, Bereich, Format}, sprache::{t, tf}, text::{groesse, kuerzen}, version::kurz};

pub fn mb(b: u64) -> String { if b == 0 { "–".into() } else { groesse(b) } }

/// „heute um 10:12“, „am 24.12.2026“
pub fn zeitpunkt(z: Option<std::time::SystemTime>) -> String {
    let Some(z) = z else { return t("noch nie geprüft").into() };
    let z: chrono::DateTime<chrono::Local> = z.into();
    if z.date_naive() == chrono::Local::now().date_naive() { tf("zuletzt geprüft heute um {}", &z.format("%H:%M").to_string()) } else { tf("zuletzt geprüft am {}", &z.format("%d.%m.%Y").to_string()) }
}

impl Laden {
    pub fn seite(&self) -> El<'_> {
        match &self.seite {
            Seite::Entdecken => self.entdecken(), Seite::Kategorien => self.kategorien(), Seite::Installiert => self.installiert(), Seite::Updates => self.updates(), Seite::Quellen => self.quellen(), Seite::App(i) => self.app_seite(i),
            Seite::Suche => self.liste_seite(tf("Ergebnisse für „{}“", self.frage.trim())),
            Seite::Bereich(b) => self.liste_seite(t(b.name()).into()),
            Seite::Sui => self.suissetux(),
            Seite::Extras => column![self.titel_gross(t("Freiwillige Extras"), t("Nichts davon ist vorinstalliert. Sie entscheiden.").into()), karten(self, self.extras())].spacing(18).into(),
        }
    }
    fn titel_gross<'a>(&self, a: &'a str, b: String) -> El<'a> { let c = column![txt(a, 32.0, self.p.text, *FETT)].spacing(4); if b.is_empty() { c.into() } else { c.push(txt(b, 15.0, self.p.matt, *SCHRIFT)).into() } }
    fn leer_text(&self, a: &'static str, b: &'static str) -> El<'_> { container(column![txt(a, 18.0, self.p.text, *FETT), txt(b, 15.0, self.p.matt, *SCHRIFT)].spacing(6).align_x(Alignment::Center)).center_x(Fill).padding([70.0, 20.0]).into() }

    /// Der Katalog ist noch unterwegs; was fehlt, kann noch kommen
    fn laedt(&self) -> bool { !self.bereit || self.prueft || self.liest > 0 }
    fn banner_bild(&self) -> El<'_> {
        let nr = self.empfehlung_ab(self.banner); let e = empfohlen(nr);
        let breit = self.innen() > 780.0;
        // Sehr schmal oder sehr grosse Schrift: Der Text geht vor
        let eng = self.innen() < 520.0;
        let (grund, bild) = bild::empfehlung(nr, !breit);
        let (hoehe, b) = (210.0, if breit { 520.0 } else { 300.0 });
        let bildchen = if eng { container(Space::new()) } else { container(image(bild).width(b).height(hoehe).content_fit(iced::ContentFit::Cover).opacity(sichtbar())) }.align_x(iced::alignment::Horizontal::Right).width(Fill).height(hoehe);
        let text = column![txt(e.titel, 32.0, 0xFFFFFF, *stil::FETT), container(txt(t(e.text), if breit { 17.0 } else { 15.0 }, 0xFFFFFF, *SCHRIFT)).width(if breit { (self.innen() - 550.0).min(410.0) } else if eng { self.innen() - 72.0 } else { self.innen() - 340.0 })].spacing(10);
        let ansehen = button(container(txt(t("Ansehen"), 15.0, 0x16244F, *FETT)).center_y(Fill)).height(40.0).padding([0.0, 20.0]).style(stil::weiss()).on_press(Message::Zu(Seite::App(e.id.into())));
        // Das Original-Logo liegt über der Zeichnung; ohne Platz für die Zeichnung fehlt auch das Logo
        let logo: El<'_> = match zeichen::empfehlung_logo(e.id) { Some((rechts, mitte, px)) if !eng => container(symbol(self, e.id, e.titel, px)).align_x(iced::alignment::Horizontal::Right).width(Fill).height(hoehe).padding(Padding { top: mitte - px / 2.0, right: rechts - px / 2.0, bottom: 0.0, left: 0.0 }).into(), _ => Space::new().into() };
        let da: Vec<usize> = (0..auswahl::EMPFEHLUNGEN.len()).filter(|i| self.app(empfohlen(*i).id).is_some()).collect();
        let punkte = row(da.into_iter().map(|i| { let an = i == nr; button(container(Space::new()).width(if an { 20.0 } else { 8.0 }).height(8.0).style({ let c = stil::fa(0xFFFFFF, if an { 1.0 } else { 0.55 }); move |_| container::Style { background: Some(c.into()), border: iced::border::rounded(4.0), ..Default::default() } })).padding([6.0, 3.0]).style(stil::unsichtbar()).on_press(Message::Banner(i)).into() }));
        let lage = container(column![text, luft(16.0), ansehen]).center_y(hoehe).padding([0.0, 36.0]);
        container(stack![self.banner_auf(stack![bildchen, logo, lage].into(), grund), /* Auf jedem Bild gut zu sehen: eigener dunkler Grund */ container(container(punkte).padding([1.0, 6.0]).style(|_| container::Style { background: Some(iced::Color::from_rgba8(8, 16, 40, 0.42).into()), border: iced::border::rounded(11.0), ..Default::default() })).align_x(iced::alignment::Horizontal::Right).align_y(iced::alignment::Vertical::Bottom).width(Fill).height(hoehe).padding([10.0, 18.0])]).height(hoehe).width(Fill).style(stil::flaeche(grund, 14.0)).into()
    }
    fn kachel(&self, b: Bereich) -> El<'_> {
        button(row![image(bild::eigenes(zeichen::bereich(b), 34)).width(34.0).height(34.0), einzeilig(t(b.name()), 15.0, self.p.text, *MITTEL)].spacing(12).align_y(Alignment::Center).height(Fill)).height(60.0).width(Fill).padding([0.0, 14.0]).style(stil::kartenknopf(self.p)).on_press(Message::Zu(Seite::Bereich(b))).into()
    }
    fn kopfzeile<'a>(&self, a: &'a str, m: Option<Message>) -> El<'a> {
        let mut r = row![ueberschrift(self.p, a), space::horizontal()].align_y(Alignment::Center);
        if let Some(m) = m { r = r.push(button(txt(t("Alle zeigen"), 14.0, self.p.akzent, *FETT)).padding([4.0, 8.0]).style(stil::still(self.p, false, 8.0)).on_press(m)) }
        r.into()
    }
    fn entdecken(&self) -> El<'_> {
        let mut c = column![].spacing(20);
        let (laedt, b) = (self.laedt(), self.beliebt());
        if self.app(empfohlen(self.empfehlung_ab(self.banner)).id).is_some() || (laedt && b.is_empty()) { c = c.push(self.banner_bild()) }
        let n = if self.innen() > 900.0 { 6 } else if self.innen() > 440.0 { 3 } else { 2 };
        c = c.push(raster(Bereich::ALLE[..6].iter().map(|b| self.kachel(*b)).collect(), n));
        if b.is_empty() {
            return if !laedt { c.push(self.leer_text(t("Noch keine Apps"), t("Verbinden Sie den Computer mit dem Internet und suchen Sie unter „Updates“ neu."))) } else { c.push(self.leer_text(t("Apps werden geladen …"), t("Beim ersten Mal dauert das einen Moment."))) }.into();
        }
        c = c.push(column![self.kopfzeile(t("Beliebt"), None), karten(self, b)].spacing(12));
        let s = self.sui();
        if !s.is_empty() { c = c.push(column![self.kopfzeile(t("Von SuisseTux"), Some(Message::Zu(Seite::Sui))), karten(self, s.into_iter().take(6))].spacing(12)) }
        let e = self.extras();
        if !e.is_empty() { c = c.push(column![self.kopfzeile(t("Freiwillige Extras"), None), txt(t("Nichts davon ist vorinstalliert. Sie entscheiden."), 14.0, self.p.matt, *SCHRIFT), karten(self, e)].spacing(12)) }
        c.into()
    }
    fn kategorien(&self) -> El<'_> {
        let p = self.p;
        let gross = |id: &'static str, name: &'static str, zahl: usize, s: Seite| -> El<'_> {
            button(row![image(bild::eigenes(id, 52)).width(52.0).height(52.0), column![txt(name, 17.0, p.text, *FETT), txt(if zahl == 1 { t("1 App").into() } else { tf("{} Apps", &zahl.to_string()) }, 14.0, p.matt, *SCHRIFT)].spacing(3)].spacing(18).align_y(Alignment::Center).height(Fill)).height(100.0).width(Fill).padding([0.0, 22.0]).style(stil::kartenknopf(p)).on_press(Message::Zu(s)).into()
        };
        let mut v: Vec<El<'_>> = Bereich::ALLE.iter().map(|b| gross(zeichen::bereich(*b), t(b.name()), self.daten.zahlen.get(b).copied().unwrap_or(0), Seite::Bereich(*b))).collect();
        v.push(gross("k-suissetux", "SuisseTux", self.sui().len(), Seite::Sui));
        v.push(gross("k-extras", t("Freiwillige Extras"), self.extras().len(), Seite::Extras));
        column![self.titel_gross(t("Kategorien"), String::new()), raster(v, self.spalten())].spacing(20).into()
    }
    fn liste_seite(&self, titel: String) -> El<'_> {
        let n = self.liste.len();
        let c = column![].spacing(18).push(column![txt(titel, 28.0, self.p.text, *FETT), txt(if n == 1 { t("1 App").into() } else { tf("{} Apps", &n.to_string()) }, 15.0, self.p.matt, *SCHRIFT)].spacing(4));
        if n == 0 { return c.push(if self.bereit { self.leer_text(t("Nichts gefunden"), t("Versuchen Sie es mit einem anderen oder kürzeren Wort.")) } else { self.leer_text(t("Apps werden geladen …"), t("Beim ersten Mal dauert das einen Moment.")) }).into() }
        c.push(karten(self, self.liste.iter().take(self.grenze).filter_map(|i| self.app(i)))).push((n > self.grenze).then(|| self.mehr())).into()
    }

    /// Am Ende einer langen Liste: Kommt es in die Nähe, wächst sie
    fn mehr(&self) -> El<'_> { iced::widget::sensor(Space::new().width(Fill).height(1.0)).key(self.grenze).anticipate(1600.0).on_show(|_| Message::Mehr).into() }
    /// Nur Programme von SuisseTux
    fn suissetux(&self) -> El<'_> {
        let v = self.sui();
        let breit = self.innen() > 640.0;
        let text = column![txt(t("Von SuisseTux gemacht"), if breit { 30.0 } else { 24.0 }, 0xFFFFFF, *FETT), container(txt(t("Eigene Programme, die genau zu diesem Desktop passen: ohne Werbung, ohne Konto, frei verfügbar."), 15.0, 0xFFFFFF, *SCHRIFT)).max_width(560.0)].spacing(8).width(Fill);
        let logo = breit.then(|| image(bild::eigenes("suissetux", 110)).width(110.0).height(110.0).opacity(sichtbar()));
        let verlauf = iced::gradient::Linear::new(iced::Degrees(100.0)).add_stop(0.0, f(0xB5246B)).add_stop(0.55, f(0xC2410C)).add_stop(1.0, f(0xE08A00));
        let kopf = container(row![text].push(logo).spacing(24).align_y(Alignment::Center)).padding([26.0, 32.0]).width(Fill).style(move |_| container::Style { background: Some(verlauf.into()), border: iced::border::rounded(14.0), ..Default::default() });
        column![kopf].push(if v.is_empty() { self.leer_text(if self.laedt() { t("Apps werden geladen …") } else { t("Noch keine Apps") }, "") } else { karten(self, v) }).spacing(20).into()
    }

    fn installiert(&self) -> El<'_> {
        let p = self.p;
        let v = self.installierte();
        let noch = v.len() > self.grenze;
        let wahl = row([(None, t("Alle")), (Some(Format::Sui), "SuisseTux"), (Some(Format::Paket), t("Systempakete")), (Some(Format::Flatpak), "Flatpak"), (Some(Format::AppImage), "AppImages")].into_iter().map(|(f, n)| button(container(einzeilig(n, 14.0, p.text, if self.filter == f { *FETT } else { *SCHRIFT })).center_y(Fill)).height(34.0).padding([0.0, 14.0]).style(stil::still(p, self.filter == f, 8.0)).on_press(Message::Filter(f)).into())).spacing(6);
        let kopf = column![self.titel_gross(t("Installiert"), if v.len() == 1 { t("1 App").into() } else { tf("{} Apps", &v.len().to_string()) }), wahl].spacing(14);
        let lose = matches!(self.filter, None | Some(Format::AppImage)).then(|| self.appimage_lose()).flatten();
        if v.is_empty() && self.filter == Some(Format::AppImage) { return column![kopf].push(if lose.is_some() { lose } else { Some(self.leer_text(t("Noch keine AppImages"), t("Laden Sie eines beim Hersteller herunter und öffnen Sie es mit einem Doppelklick."))) }).spacing(18).into() }
        if v.is_empty() { return column![kopf, self.leer_text(t("Nichts in dieser Auswahl"), t("Unter „Entdecken“ finden Sie neue Apps."))].spacing(18).into() }
        let breit = self.innen() > 640.0;
        let zeilen = v.into_iter().take(self.grenze).filter_map(|a| {
            let x = a.installiert()?;
            let mut r = row![symbol(self, &a.id, &a.name, 40.0), column![einzeilig(kuerzen(&a.name, 40), 15.0, p.text, *FETT), einzeilig(kern::text::kuerzen_wort(&a.kurz, if breit { 58 } else { 30 }), 13.0, p.matt, *SCHRIFT)].spacing(2).width(Fill).clip(true)].spacing(18).align_y(Alignment::Center);
            if breit { r = r.push(container(schild(p, x.format, x.installiert.as_deref().unwrap_or(""), 12.0)).width(210.0)) }
            r = r.push(crate::ansicht::tat(self, a)).push(zeichnung(zeichen::RECHTS, p.matt, 16, 2.0));
            Some(button(r.height(Fill)).height(68.0).width(Fill).padding([0.0, 20.0]).style(stil::still(p, false, 11.0)).on_press(Message::Zu(Seite::App(a.id.clone()))).into())
        }).collect();
        column![kopf].push(lose).push(block(p, zeilen)).push(noch.then(|| self.mehr())).spacing(18).into()
    }

    fn app_seite<'a>(&'a self, id: &'a str) -> El<'a> {
        let p = self.p;
        let Some(a) = self.app(id) else { return if !self.laedt() { self.leer_text(t("Nicht gefunden"), t("Diese App gibt es in den Quellen nicht mehr.")) } else { self.leer_text(t("Apps werden geladen …"), t("Beim ersten Mal dauert das einen Moment.")) } };
        let Some(x) = self.angebot(a) else { return self.leer_text(t("Nicht gefunden"), t("Diese App gibt es in den Quellen nicht mehr.")) };
        let fern = self.angaben.get(&x.paket).cloned().flatten();
        let da = x.installiert.is_some();
        let starten = x.oeffenbar();
        let knoepfe: El<'a> = if let Some(l) = self.auftrag_zu(id) {
            let mut c = column![txt(schritt_text(l), 14.0, p.matt, *MITTEL), self.balken(l, Fixed(230.0))].spacing(9).align_x(Alignment::End);
            if l.abbrechbar { c = c.push(button(txt(t("Abbrechen"), 14.0, p.akzent, *FETT)).padding([2.0, 0.0]).style(stil::unsichtbar()).on_press(Message::Abbrechen)) }
            c.into()
        } else if self.wartet(id) {
            let s: std::borrow::Cow<'a, str> = match self.platz(id) { None => t("Wartet …").into(), Some(1) => t("Wartet als Nächste").into(), Some(n) => tf("Wartet, Platz {} in der Reihe", &n.to_string()).into() };
            column![txt(s, 15.0, p.matt, *MITTEL), button(txt(t("Abbrechen"), 14.0, p.akzent, *FETT)).padding([2.0, 0.0]).style(stil::unsichtbar()).on_press(Message::NichtWarten(a.id.clone()))].spacing(7).align_x(Alignment::End).into()
        } else {
            let gross = |s: &'a str, st, m| -> El<'a> { button(container(einzeilig2(s)).center_y(Fill)).height(48.0).padding([0.0, 26.0]).style(st).on_press(m).into() };
            let mut r = row![].spacing(12);
            if da { r = r.push(if a.fest() { txt(t("Gehört zum System"), 15.0, p.matt, *MITTEL) } else { gross(t("Deinstallieren"), stil::neben(p), Message::Entfernen(a.id.clone())) }).align_y(Alignment::Center); if starten { r = r.push(gross(t("Öffnen"), stil::haupt(p), Message::Oeffnen(a.id.clone()))) } }
            else { r = r.push(gross(t("Installieren"), stil::haupt(p), Message::Installieren(a.id.clone()))) }
            r.into()
        };
        let unter = if a.hersteller.is_empty() { a.kurz.clone() } else if a.kurz.is_empty() { a.hersteller.clone() } else { format!("{} · {}", a.kurz, a.hersteller) };
        let namen = column![txt(a.name.as_str(), 32.0, p.text, *FETT), txt(kern::text::kuerzen_wort(&unter, 140), 16.0, p.matt, *SCHRIFT), container(schild(p, x.format, "", 13.0)).padding(Padding::ZERO.top(4.0))].spacing(4).width(Fill);
        let kopf: El<'a> = if self.innen() > 640.0 { row![symbol(self, id, &a.name, 88.0), namen, knoepfe].spacing(28).align_y(Alignment::Center).into() } else { column![row![symbol(self, id, &a.name, 72.0), namen].spacing(18).align_y(Alignment::Center), knoepfe].spacing(16).into() };

        let eigen = x.format == Format::Flatpak && !x.quelle.is_empty() && x.quelle != "flathub";
        // In keiner Quelle: von Hand aus einer Datei installiert. Flatpak nennt die Herkunft eines Bündels „…-origin“, auch wenn die App im Katalog steht.
        let datei = x.format == Format::Paket && self.herkunft.get(&x.paket).cloned().flatten().is_some_and(|(h, r)| h.is_empty() && r.is_empty())
            || x.format == Format::Flatpak && !eigen && self.daten.flatpaks.iter().any(|f| f.kennung == x.paket && f.quelle.ends_with("-origin"));
        let quelle = match x.format { _ if datei => t("Datei").into(), Format::Sui => "SuisseTux".to_string(), Format::Flatpak if eigen => x.quelle.clone(), Format::Flatpak => "Flathub".into(), Format::AppImage => if x.quelle.is_empty() { t("Datei").into() } else { x.quelle.clone() }, Format::Paket if x.paket == CLAUDE => "Anthropic".into(), Format::Paket => self.herkunft.get(&x.paket).cloned().flatten().map(|(h, r)| kern::apt::anbieter(&h, &r)).unwrap_or_else(|| "–".into()) };
        let version = x.installiert.as_deref().filter(|v| !v.is_empty()).map(str::to_string).or_else(|| (!x.version.is_empty()).then(|| x.version.clone())).or_else(|| fern.as_ref().map(|f| f.version.clone())).unwrap_or_default();
        let (laden, belegt) = match &fern { Some(f) if f.laden > 0 => (f.laden, f.belegt), _ => (x.laden, x.belegt) };
        let werte = [(t("Paketformat"), format_name(x.format).to_string()), (t("Version"), { let v = kurz(&version); if v.is_empty() { t("neueste").into() } else { v } }), (t("Quelle"), quelle.clone()), (t("Download"), mb(laden)), (t("Belegt"), mb(belegt)), (t("Lizenz"), if a.lizenz.is_empty() { "–".into() } else if a.lizenz == "proprietär" { t("proprietär").into() } else { kuerzen(&a.lizenz, 26) })];
        let felder: Vec<El<'a>> = werte.into_iter().map(|(n, w)| column![einzeilig(n, 13.0, p.matt, *SCHRIFT), einzeilig(w, 15.0, p.text, *FETT)].spacing(3).into()).collect();
        let felder: El<'a> = if self.innen() > 760.0 {
            let mut r = row![].spacing(24).height(42.0);
            for (i, e) in felder.into_iter().enumerate() { if i > 0 { r = r.push(container(Space::new()).width(1.0).height(Fill).style(stil::flaeche(p.linie, 0.0))) } r = r.push(e) }
            r.into()
        } else { raster(felder.into_iter().map(|e| container(e).width(Fill).clip(true).into()).collect(), 3) };

        let mut c = column![kopf, felder].spacing(22);
        // Was die App beim ersten Öffnen fragt, steht hier schon vorher in der eigenen Sprache
        if let Some(e) = self.erststart.filter(|e| e.id == a.id && e.format == x.format) { c = c.push(hinweis(p, zeichen::INFO, t(e.titel).into(), t(e.text).into(), None)) }
        if let Some(g) = fern.as_ref().map(|f| f.grundlage).filter(|g| *g > 0 && !da) { c = c.push(txt(tf("Einmalig kommen {} gemeinsame Grundlagen dazu, die sich Flatpak-Apps teilen.", &groesse(g)), 14.0, p.matt, *SCHRIFT)) }
        if a.angebote.len() > 1 {
            let wahl = a.angebote.iter().map(|y| {
                let an = y.format == x.format;
                let zusatz = if y.installiert.is_some() { t("Installiert").to_string() } else if y.laden > 0 { groesse(y.laden) } else { String::new() };
                let kreis = container(container(Space::new()).width(if an { 10.0 } else { 14.0 }).height(if an { 10.0 } else { 14.0 }).style(stil::flaeche(if an { p.auf } else { p.karte }, 7.0))).center(20.0).style(stil::flaeche(if an { p.akzent } else { p.rand }, 10.0));
                button(row![kreis, schild(p, y.format, y.installiert.as_deref().unwrap_or(&y.version), 13.0), space::horizontal(), einzeilig(zusatz, 13.0, p.matt, *SCHRIFT)].spacing(14).align_y(Alignment::Center).height(Fill)).height(54.0).width(Fill).padding([0.0, 16.0]).style(stil::kartenknopf(p)).on_press(Message::Format(a.id.clone(), y.format)).into()
            }).collect();
            c = c.push(column![txt(t("Paketformat wählen"), 15.0, p.text, *FETT), raster(wahl, self.spalten().max(2))].spacing(10));
        }
        let fotos: Vec<El<'a>> = a.bilder.iter().take(6).enumerate().filter_map(|(i, b)| {
            let platz = self.fotos.get(&b.klein);
            // Nicht geladen: Der Platz verschwindet, statt leer zu bleiben
            if matches!(platz, Some(None)) { return None }
            let n = if self.innen() > 700.0 { 3.0 } else { 2.0 };
            let w = (self.innen() - 16.0 * (n - 1.0)) / n;
            let h = w * 0.6;
            Some(match platz.cloned().flatten() {
                Some(g) => button(container(image(g).content_fit(iced::ContentFit::Contain).border_radius(10.0).opacity(sichtbar())).center_x(w).center_y(h).style(stil::flaeche(if p.dunkel { p.karte } else { 0xECEEF2 }, 12.0))).padding(0).style(stil::unsichtbar()).on_press(Message::FotoGross(i)).into(),
                None => container(txt(t("Bild wird geladen …"), 13.0, p.matt, *SCHRIFT)).center_x(w).center_y(h).style(stil::flaeche(if p.dunkel { p.karte } else { 0xECEEF2 }, 12.0)).into(),
            })
        }).collect();
        if !fotos.is_empty() {
            let n = if self.innen() > 700.0 { 3 } else { 2 };
            c = c.push(row(fotos.into_iter().take(n)).spacing(16));
        }
        if !a.text.is_empty() { c = c.push(container(column(a.text.iter().take(40).map(|z| iced::widget::text(z.as_str()).size(stil::px(16.0)).line_height(1.55).font(*SCHRIFT).color(f(p.text)).into())).spacing(10)).max_width(860.0)) }
        let punkt = |gut: Option<bool>, titel: String, s: String| -> El<'a> { punkt(p, gut, titel, s) };
        let bild = x.format == Format::AppImage;
        let mut s: Vec<El<'a>> = vec![if bild { self.appimage_sicher(&x.paket) } else if datei { punkt(Some(false), t("Aus einer Datei installiert").into(), t("Niemand hat sie geprüft. Neue Fassungen gibt es beim Hersteller, ausser er hat eine eigene Quelle eingerichtet.").into()) } else if eigen { punkt(None, t("Aus einer Datei installiert").into(), t("Diese App steht nicht im Katalog von Sui-Software").into()) } else { punkt(Some(true), tf("Kommt von {}", if quelle == "–" { "Debian" } else { &quelle }), t("Die Unterschrift wird vor der Installation geprüft").into()) }];
        if x.format == Format::Flatpak {
            if !eigen && !datei { s.push(if x.geprueft { punkt(Some(true), t("Hersteller bestätigt").into(), t("Flathub hat geprüft, dass die App vom Hersteller selbst kommt").into()) } else { punkt(None, t("Von der Gemeinschaft gepflegt").into(), t("Der Hersteller ist bei Flathub nicht bestätigt").into()) }) }
            if let Some(r) = fern.as_ref().map(|f| &f.rechte) { s.push(rechte(p, r)) }
        } else { s.push(punkt(None, t("Läuft mit Ihren Rechten").into(), t("Wie jedes Programm des Systems, ohne Abschottung").into())) }
        let sicher = container(column![txt(t("Sicherheit"), 18.0, p.text, *FETT)].extend(s).spacing(16)).padding(24).width(Fill).style(stil::karte(p));
        let mut w = column![txt(t("Angaben"), 18.0, p.text, *FETT)].spacing(14);
        for (n, v) in [(t("Hersteller"), a.hersteller.as_str()), (t("Paketname"), x.paket.as_str()), (t("Genaue Version"), version.as_str())] { if !v.is_empty() { w = w.push(column![txt(n, 13.0, p.matt, *SCHRIFT), txt(kuerzen(v, 60), 15.0, p.text, *MITTEL)].spacing(2)) } }
        if let Some(u) = kern::text::webadresse(&a.webseite) { w = w.push(button(row![zeichnung(zeichen::WELT, p.akzent, 17, 2.0), txt(t("Webseite öffnen"), 15.0, p.akzent, *FETT)].spacing(9).align_y(Alignment::Center)).padding(0).style(stil::unsichtbar()).on_press(Message::Adresse(u))) }
        let angaben = container(w).padding(24).width(Fill).style(stil::karte(p));
        if bild { c = c.push(self.appimage_karte(id)) }
        c = c.push(if self.innen() > 700.0 { El::from(row![sicher, angaben].spacing(20)) } else { column![sicher, angaben].spacing(16).into() });
        c.into()
    }

    /// Updates sind eingespielt, laufen aber erst nach dem nächsten Start
    pub fn neustart_fehlt(&self, n: Option<&crate::app::Neues>) -> bool { !self.daten.neustart.is_empty() || n.is_some_and(|n| n.firmware.neustart) || self.daten.treiber.as_ref().is_some_and(|x| x.stand.lage == kern::treiber::Lage::Eingespielt) }
    /// So heisst eine Zeile der Seite „Updates“
    pub fn zeilenname(&self, z: &Zeile) -> String {
        match &z.art {
            Zeilenart::Kernel => t("Linux-Kernel").into(), Zeilenart::Grafik => t("NVIDIA-Grafiktreiber").into(), Zeilenart::SuisseTux => "SuisseTux".into(), Zeilenart::Teile => tf("Weitere Systemteile ({})", &z.zahl.to_string()), Zeilenart::Laufzeiten => tf("Grundlagen für Flatpak-Apps ({})", &z.zahl.to_string()),
            Zeilenart::Mozilla(i) => self.app(i).map(|a| a.name.clone()).unwrap_or_else(|| z.titel.clone()), Zeilenart::App | Zeilenart::Flatpak | Zeilenart::AppImage => z.pakete.iter().find_map(|x| self.daten.mit_paket(x)).map(|a| a.name.clone()).unwrap_or_else(|| z.titel.clone()),
        }
    }
    fn update_zeile<'a>(&'a self, z: &Zeile) -> El<'a> {
        let p = self.p;
        let app = match &z.art { Zeilenart::Mozilla(i) => self.app(i), Zeilenart::App | Zeilenart::Flatpak | Zeilenart::AppImage => z.pakete.iter().find_map(|x| self.daten.mit_paket(x)), _ => None };
        let eigen = |i: &'static str| -> El<'a> { image(bild::eigenes(i, 40)).width(40.0).height(40.0).opacity(sichtbar()).into() };
        let name = self.zeilenname(z);
        let bild: El<'a> = match &z.art {
            Zeilenart::Kernel => eigen("kernel"), Zeilenart::Grafik => eigen("grafik"), Zeilenart::SuisseTux => eigen("suissetux"), Zeilenart::Teile | Zeilenart::Laufzeiten => eigen("teile"),
            _ => match app { Some(a) => symbol(self, &a.id, &a.name, 40.0), None => symbol(self, &z.titel, &name, 40.0) }
        };
        let da = (z.art == Zeilenart::Flatpak).then(|| {
            // Dieselbe App kann fürs System und für den Benutzer da sein: die Fassung dort, wo das Update wartet
            let ort = self.neues.as_ref().and_then(|n| n.flatpaks.iter().find(|f| z.pakete.contains(&f.kennung))).map(|f| f.ort);
            self.daten.flatpaks.iter().find(|f| z.pakete.contains(&f.kennung) && ort.is_none_or(|o| o == f.ort)).map(|f| f.version.clone())
        }).flatten().unwrap_or_else(|| z.alt.clone());
        let fassung = if z.art == Zeilenart::Flatpak && !da.is_empty() && !z.neu.is_empty() && da != z.neu { format!("{da} → {}", z.neu) } else if z.art == Zeilenart::Teile || z.art == Zeilenart::Laufzeiten { String::new() } else if z.alt.is_empty() || z.alt == z.neu { if z.neu.is_empty() { t("Neue Version").into() } else { z.neu.clone() } } else { format!("{} → {}", z.alt, z.neu) };
        let fassung = if z.art == Zeilenart::Kernel && !fassung.is_empty() { format!("{} → {fassung}", crate::app::kernel_kurz(&rustix::system::uname().release().to_string_lossy())) } else { fassung };
        let klapp = z.art == Zeilenart::Teile;
        let mut r = row![bild, einzeilig(kuerzen(&name, 42), 15.0, p.text, *FETT), space::horizontal()].spacing(20).align_y(Alignment::Center);
        if self.innen() > if fassung.is_empty() { 700.0 } else { 560.0 } { r = r.push(container(einzeilig(kuerzen(&fassung, 34), 15.0, p.matt, *SCHRIFT)).width(230.0)) }
        r = r.push(container(einzeilig(mb(z.groesse), 15.0, p.matt, *SCHRIFT)).width(80.0).align_x(iced::alignment::Horizontal::Right));
        if klapp { r = r.push(container(zeichnung(if self.offen.contains("teile") { zeichen::UNTEN } else { zeichen::RECHTS }, p.matt, 16, 2.2)).width(if self.innen() > 700.0 { 116.0 } else { 20.0 }).align_x(iced::alignment::Horizontal::Right)) }
        else if self.innen() > 700.0 {
            let einzeln = matches!(z.art, Zeilenart::Mozilla(_) | Zeilenart::App | Zeilenart::Flatpak | Zeilenart::AppImage);
            let k: El<'a> = match app.and_then(|a| self.auftrag_zu(&a.id)) {
                Some(l) => self.balken(l, Fixed(104.0)),
                None if einzeln && self.laeuft.is_none() => button(txt(t("Aktualisieren"), 14.0, p.akzent, *FETT)).padding([6.0, 8.0]).style(stil::still(p, false, 8.0)).on_press(Message::Aktualisieren(z.pakete.clone(), name.clone(), z.art == Zeilenart::Flatpak)).into(),
                None => Space::new().into(),
            };
            r = r.push(container(k).width(116.0).align_x(iced::alignment::Horizontal::Right));
        }
        let zeile = container(r).height(66.0).padding([0.0, 20.0]).center_y(66.0);
        if !klapp { return zeile.into() }
        let mut c = column![button(zeile).padding(0).width(Fill).style(stil::still(p, false, 11.0)).on_press(Message::Ausklappen("teile"))];
        if self.offen.contains("teile") && let Some(n) = &self.neues {
            let liste = n.plan.hoch.iter().chain(&n.plan.neu).filter(|x| z.pakete.contains(&x.name)).map(|x| { let (a, b) = kern::version::paar(&x.alt, &x.neu); row![container(einzeilig(kuerzen(&x.name, 48), 13.0, p.text, *SCHRIFT)).width(Fill).clip(true), container(einzeilig(if a.is_empty() { b } else { format!("{a} → {b}") }, 13.0, p.matt, *SCHRIFT)).width(330.0).clip(true)].into() });
            c = c.push(container(column(liste).spacing(6)).padding(Padding { top: 4.0, bottom: 18.0, left: 80.0, right: 20.0 }));
        }
        c.into()
    }
    fn updates(&self) -> El<'_> {
        let p = self.p;
        let z = self.zeilen();
        let n = self.neues.as_deref();
        let fest = n.map_or(0, |n| n.firmware.updates.len());
        let zahl = z.len() + fest;
        let leer = n.is_none_or(|n| n.leer());
        let fehler = n.and_then(|n| n.grund).filter(|g| !matches!(g, Grund::KeinRecht | Grund::Abgebrochen));
        let titel = if self.laeuft.as_ref().is_some_and(|l| l.auftrag.app.is_none()) { t("Updates werden installiert").to_string() } else if self.prueft && leer { t("Suche nach Updates …").into() } else if n.is_none() { t("Updates").into() } else if zahl == 1 { t("1 Update bereit").into() } else if zahl > 1 { tf("{} Updates bereit", &zahl.to_string()) } else if fehler.is_some() || self.daten.liegengeblieben { t("Updates").into() } else { t("Alles ist aktuell").into() };
        let zeit = zeitpunkt(self.daten.geprueft.max(n.and_then(|n| n.wann).filter(|_| fehler.is_none())));
        let unter = match n.map(|n| n.laden_von(Umfang::Alles)).filter(|b| *b > 0) { Some(b) => format!("{}, {zeit}", groesse(b)), None => { let mut c = zeit.chars(); c.next().map(|e| e.to_uppercase().chain(c).collect()).unwrap_or_default() } };
        let frei = self.laeuft.is_none() && !self.prueft;
        let knoepfe = knopf(if self.prueft { t("Prüft …") } else { t("Neu prüfen") }, stil::neben(p), frei.then_some(Message::Pruefen));
        let text = column![txt(titel, 28.0, p.text, *FETT), txt(unter, 15.0, p.matt, *SCHRIFT)].spacing(3);
        let mut c = column![if self.innen() > 640.0 { El::from(row![text.width(Fill), knoepfe].align_y(Alignment::Center)) } else { column![text, knoepfe].spacing(14).into() }].spacing(20);
        if let Some(l) = self.laeuft.as_ref().filter(|l| l.auftrag.app.is_none()) {
            let mut s = column![row![txt(schritt_text(l), 15.0, p.text, *FETT), space::horizontal(), einzeilig(kuerzen(&l.paket, 40), 14.0, p.matt, *SCHRIFT)], self.balken(l, Fill)].spacing(12);
            if l.abbrechbar { s = s.push(button(txt(t("Abbrechen"), 14.0, p.akzent, *FETT)).padding(0).style(stil::unsichtbar()).on_press(Message::Abbrechen)) } else { s = s.push(txt(t("Bitte lassen Sie den Computer eingeschaltet. Sie können normal weiterarbeiten."), 14.0, p.matt, *SCHRIFT)) }
            c = c.push(container(s).padding(20).width(Fill).style(stil::karte(p)));
        }
        if self.laeuft.as_ref().is_none_or(|l| l.auftrag.app.is_some()) { c = c.push(self.umfang_wahl(frei)) }
        if self.neustart_fehlt(n) {
            c = c.push(hinweis(p, zeichen::NEUSTART, t("Neustart nötig").into(), t("Updates sind installiert und wirken nach dem nächsten Start.").into(), Some(knopf(t("Neu starten"), stil::haupt(p), self.laeuft.is_none().then_some(Message::Neustart)))));
        } else if let Some(n) = n.filter(|n| !n.plan.neustart.is_empty()) {
            let was = if n.plan.neustart.iter().any(|x| x.starts_with("linux-image-")) { t("Der Kernel wird erneuert. Sie bestimmen, wann neu gestartet wird.") } else { t("Teile des Systems werden erneuert. Sie bestimmen, wann neu gestartet wird.") };
            c = c.push(hinweis(p, zeichen::NEUSTART, t("Danach ist ein Neustart nötig").into(), was.into(), None));
        }
        if self.daten.liegengeblieben && self.laeuft.is_none() { c = c.push(hinweis(p, zeichen::ACHTUNG, t("Ein Update ist nicht fertig geworden").into(), t("Sui-Software führt es zu Ende. Ihre Dateien sind davon nicht betroffen.").into(), Some(knopf(t("Nochmals versuchen"), stil::haupt(p), frei.then_some(Message::Fertigstellen))))) }
        if let Some(g) = fehler { let (a, b) = crate::ansicht::fehler_text(g); c = c.push(hinweis(p, zeichen::ACHTUNG, t(a).into(), b.into(), None)) }
        else if let Some(n) = n {
            let (falsch, weg): (Vec<&str>, Vec<&str>) = n.nicht_erreicht.iter().map(String::as_str).partition(|q| q.starts_with(kern::auftrag::FALSCH));
            if !falsch.is_empty() { c = c.push(hinweis(p, zeichen::ACHTUNG, t("Unterschrift ungültig").into(), tf("Von dort wird nichts installiert: {}", &falsch.iter().map(|q| q.trim_start_matches(kern::auftrag::FALSCH)).collect::<Vec<_>>().join(", ")), None)) }
            if !weg.is_empty() { c = c.push(hinweis(p, zeichen::ACHTUNG, t("Nicht alle Quellen waren erreichbar").into(), weg.join(", "), None)) }
        }
        if let Some(n) = n.filter(|n| !n.stumm.is_empty()) { c = c.push(hinweis(p, zeichen::ACHTUNG, tf("{} war nicht erreichbar", &n.stumm.iter().map(|q| if q == "flathub" { "Flathub" } else { q }).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>().join(", ")), t("Updates für Flatpak-Apps können in dieser Liste fehlen.").into(), None)) }
        let gruppe = |titel: &'static str, f: &dyn Fn(&Zeilenart) -> bool| -> Option<El<'_>> { let v: Vec<El<'_>> = z.iter().filter(|z| f(&z.art)).map(|z| self.update_zeile(z)).collect(); (!v.is_empty()).then(|| column![txt(titel, 18.0, p.text, *FETT), block(p, v)].spacing(12).into()) };
        c = c.push(gruppe(t("System"), &|a| matches!(a, Zeilenart::Kernel | Zeilenart::Grafik | Zeilenart::SuisseTux)));
        // Firefox und Thunderbird stehen immer da, auch wenn nichts ansteht
        let mozilla: Vec<El<'_>> = ["firefox", "thunderbird"].into_iter().filter_map(|i| {
            if let Some(z) = z.iter().find(|z| z.art == Zeilenart::Mozilla(i)) { return Some(self.update_zeile(z)) }
            let a = self.app(i)?;
            let v = a.installiert()?.installiert.clone()?;
            let mut r = row![symbol(self, i, &a.name, 40.0), einzeilig(a.name.as_str(), 15.0, p.text, *FETT), space::horizontal(), einzeilig(kurz(&v), 15.0, p.matt, *SCHRIFT)].spacing(20).align_y(Alignment::Center);
            if n.is_some() && fehler.is_none() { r = r.push(row![zeichnung(zeichen::HAKEN, p.gut, 16, 2.6), einzeilig(t("Aktuell"), 14.0, p.matt, *MITTEL)].spacing(8).align_y(Alignment::Center)) }
            Some(container(r).padding([0.0, 20.0]).center_y(66.0).into())
        }).collect();
        if !mozilla.is_empty() { c = c.push(column![txt(t("Internet und E-Mail"), 18.0, p.text, *FETT), block(p, mozilla)].spacing(12)) }
        c = c.push(gruppe(t("Apps"), &|a| matches!(a, Zeilenart::App | Zeilenart::Flatpak | Zeilenart::AppImage)));
        c = c.push(gruppe(t("Weiteres"), &|a| matches!(a, Zeilenart::Teile | Zeilenart::Laufzeiten)));
        c = c.push(self.firmware_updates()).push(self.stand());
        let netz = |a: &'static str, b: &'static str| -> El<'_> { container(row![zeichnung(zeichen::HAKEN, p.gut, 18, 2.6), column![txt(a, 15.0, p.text, *FETT), txt(b, 14.0, p.matt, *SCHRIFT)].spacing(3).width(Fill)].spacing(16).align_y(Alignment::Center)).padding([14.0, 20.0]).into() };
        c.push(column![txt(t("Sicherheitsnetz"), 18.0, p.text, *FETT), block(p, vec![netz(t("Sicherheitsupdates kommen von selbst"), t("Täglich im Hintergrund. Neu gestartet wird nie ohne Sie.")), netz(t("Der bisherige Kernel bleibt"), t("Startet der neue nicht, wählen Sie beim Einschalten den alten")), netz(t("Abbruch ist kein Problem"), t("Fällt der Strom aus, stellt der nächste Lauf das Update fertig"))])].spacing(12)).into()
    }

    fn quellen(&self) -> El<'_> {
        let p = self.p;
        let mut c = column![self.titel_gross(t("Quellen"), t("Von hier kommen Apps und Updates. Jede Quelle ist mit einer Unterschrift gesichert.").into())].spacing(20);
        for (x, titel, s) in [(Format::Sui, "SuisseTux", t("Eigene Programme von SuisseTux")), (Format::Paket, t("Systempakete"), t("Paketquellen des Systems und Hersteller, die ihre Programme selbst anbieten")), (Format::Flatpak, "Flatpak", t("Apps in einer eigenen, abgeschotteten Umgebung"))] {
            let v: Vec<El<'_>> = self.daten.quellen.iter().filter(|q| q.format == x).map(|q| container(row![container(zeichnung(zeichen::SCHILD, 0xFFFFFF, 20, 2.0)).center(38.0).style(stil::kachel(match x { Format::Sui => 0xB3261E, Format::Paket => 0x1769DE, Format::Flatpak => 0x6D28D9, Format::AppImage => 0xB45309 }, 38.0)), column![txt(q.name.as_str(), 15.0, p.text, *FETT), txt(q.ort.as_str(), 14.0, p.matt, *SCHRIFT)].spacing(2).width(Fill), einzeilig(if q.geprueft { t("Unterschrift geprüft") } else { t("Ohne Unterschrift") }, 14.0, if q.geprueft { p.matt } else { p.warn }, *MITTEL)].spacing(18).align_y(Alignment::Center)).padding([14.0, 20.0]).into()).collect();
            let inhalt = if v.is_empty() { txt(if self.bereit { t("Auf diesem Computer nicht eingerichtet") } else { "…" }, 14.0, p.matt, *SCHRIFT) } else { block(p, v) };
            c = c.push(column![txt(titel, 18.0, p.text, *FETT), txt(s, 14.0, p.matt, *SCHRIFT), luft(2.0), inhalt].spacing(6));
        }
        if !self.daten.appimages.is_empty() {
            let v = self.daten.appimages.iter().map(|e| container(row![symbol(self, &e.id, &e.name, 38.0), column![txt(e.name.as_str(), 15.0, p.text, *FETT), txt(e.quelle.as_ref().filter(|_| e.hat_ort()).map(|q| q.ort()).unwrap_or_else(|| t("Kein Original-Ort bekannt, darum keine Updates").into()), 14.0, p.matt, *SCHRIFT)].spacing(2).width(Fill)].spacing(16).align_y(Alignment::Center)).padding([12.0, 20.0]).into()).collect();
            c = c.push(column![txt("AppImages", 18.0, p.text, *FETT), txt(t("Einzelne Programme direkt vom Hersteller. Neue Fassungen kommen nur vom selben Ort und werden vor dem Tausch geprüft."), 14.0, p.matt, *SCHRIFT), luft(2.0), block(p, v)].spacing(6));
        }
        c.into()
    }
}
fn einzeilig2<'a>(s: &'a str) -> El<'a> { iced::widget::text(s).size(stil::px(16.0)).font(*FETT).wrapping(iced::widget::text::Wrapping::None).into() }
/// Für Tests: jede App auf der ersten Seite
pub fn sichtbare(l: &Laden) -> Vec<&App> { l.beliebt() }
