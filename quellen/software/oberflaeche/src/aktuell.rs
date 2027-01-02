// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seite „Updates“: Was geprüft wurde und schon aktuell ist, Firmware und NVIDIA-Treiber
use crate::{app::Umfang, ansicht::{El, block, einzeilig, hinweis, knopf, luft, symbol, txt, zeichnung}, app::{Laden, Message}, bild, seiten::{mb, zeitpunkt}, stil::{self, FETT, MITTEL, SCHRIFT, f, sichtbar}, zeichen};
use iced::{Alignment, Length::Fill, Padding, widget::{button, column, container, image, row, space, toggler}};
use kern::{dauer::worte, firmware::{NAMEN, Update}, kwin::{self, Sperre}, sprache::{t, tf}, text::{groesse, kuerzen}, treiber::Lage};

/// fwupd nennt manches technisch; dafür gibt es eigene, übersetzte Namen
pub fn firmware_name(n: &str) -> String {
    let _ = (t("Sperrliste für Secure Boot"), t("Schlüssel für Secure Boot"), t("BIOS des Computers"));
    if NAMEN.contains(&n) { t(NAMEN[NAMEN.iter().position(|x| *x == n).unwrap_or(0)]).into() } else { n.into() }
}
fn eigen<'a>(i: &'static str) -> El<'a> { image(bild::eigenes(i, 40)).width(40.0).height(40.0).opacity(sichtbar()).into() }

impl Laden {
    /// Stand rechts in der Zeile: Häkchen, Anzahl oder nichts, solange noch geprüft wird
    fn lage<'a>(&self, warten: Option<usize>) -> El<'a> {
        let p = self.p;
        match warten {
            None => einzeilig(if self.prueft { t("Prüft …") } else { t("Nicht geprüft") }, 14.0, if self.prueft { p.matt } else { p.warn }, *MITTEL),
            Some(0) => row![zeichnung(zeichen::HAKEN, p.gut, 16, 2.6), einzeilig(t("Aktuell"), 14.0, p.matt, *MITTEL)].spacing(8).align_y(Alignment::Center).into(),
            Some(1) => einzeilig(t("1 Update"), 14.0, p.akzent, *FETT), Some(n) => einzeilig(tf("{} Updates", &n.to_string()), 14.0, p.akzent, *FETT),
        }
    }
    fn stand_zeile<'a>(&self, bild: El<'a>, titel: &'a str, unter: String, rechts: El<'a>, klapp: Option<&'static str>) -> El<'a> {
        let p = self.p;
        let mut r = row![bild, column![txt(titel, 15.0, p.text, *FETT), txt(unter, 13.0, p.matt, *SCHRIFT)].spacing(2).width(Fill), rechts].spacing(20).align_y(Alignment::Center);
        let Some(k) = klapp else { return container(r).padding([13.0, 20.0]).width(Fill).into() };
        r = r.push(zeichnung(if self.offen.contains(k) { zeichen::UNTEN } else { zeichen::RECHTS }, p.matt, 16, 2.2));
        button(r).padding([13.0, 20.0]).width(Fill).style(stil::still(p, false, 11.0)).on_press(Message::Ausklappen(k)).into()
    }
    fn schalter<'a>(&self, an: bool, m: fn(bool) -> Message) -> El<'a> { self.schalter_mit(an, m) }
    pub fn schalter_mit<'a>(&self, an: bool, m: impl Fn(bool) -> Message + 'a) -> El<'a> {
        let p = self.p;
        let (akzent, auf, aus, karte) = (f(p.akzent), f(p.auf), f(p.rand), f(p.karte));
        toggler(an).size(24.0).on_toggle(m).style(move |_, st| {
            let an = matches!(st, toggler::Status::Active { is_toggled: true } | toggler::Status::Hovered { is_toggled: true } | toggler::Status::Disabled { is_toggled: true });
            toggler::Style { background: if an { akzent } else { aus }.into(), background_border_width: 0.0, background_border_color: iced::Color::TRANSPARENT, foreground: if an { auf } else { karte }.into(), foreground_border_width: 0.0, foreground_border_color: iced::Color::TRANSPARENT, text_color: None, border_radius: None, padding_ratio: 0.14 }
        }).into()
    }
    fn liste<'a>(&self, v: Vec<El<'a>>) -> El<'a> { container(column(v).spacing(9)).padding(Padding { top: 2.0, bottom: 18.0, left: 80.0, right: 20.0 }).into() }
    fn kleine_zeile<'a>(&self, bild: Option<El<'a>>, name: &str, version: String, neu: bool) -> El<'a> {
        let p = self.p;
        row![].push(bild).push(container(einzeilig(kuerzen(name, 46), 14.0, p.text, *SCHRIFT)).width(Fill).clip(true)).push(einzeilig(kuerzen(&version, 44), 14.0, if neu { p.akzent } else { p.matt }, if neu { *FETT } else { *SCHRIFT })).spacing(12).align_y(Alignment::Center).into()
    }

    /// Alles, was geprüft wird, mit Zeitpunkt: So sieht man auch ohne Update, dass nichts vergessen geht
    pub fn stand(&self) -> El<'_> {
        let p = self.p;
        let n = self.neues.as_deref();
        let zeile = |a: String, z| format!("{a}, {}", zeitpunkt(z));
        let d = &self.daten;
        let system = n.filter(|n| n.grund.is_none()).map(|n| n.plan.hoch.len() + n.plan.neu.len());
        let mut v = vec![self.stand_zeile(eigen("teile"), t("Systempakete"), zeile(tf("{} Pakete", &d.pakete.len().to_string()), d.geprueft), if d.liegengeblieben && system == Some(0) { einzeilig(t("Nicht fertig"), 14.0, p.warn, *MITTEL) } else { self.lage(system) }, None)];

        // Flatpak: jede App steht da, ob mit Update oder ohne
        let apps: Vec<_> = d.flatpaks.iter().filter(|f| !f.laufzeit).collect();
        let grundlagen = d.flatpaks.len() - apps.len();
        let wann = n.and_then(|n| n.wann);
        let warten = n.filter(|n| n.stumm.is_empty() || !n.flatpaks.is_empty()).map(|n| n.flatpaks.len() + usize::from(n.nvidia.is_some() && n.flatpaks.is_empty()));
        if d.flatpaks.is_empty() { v.push(self.stand_zeile(eigen("flatpak"), t("Flatpak-Programme"), t("Keine installiert").into(), luft(0.0), None)) } else {
            let zahl = if apps.len() == 1 { t("1 Programm").into() } else { tf("{} Programme", &apps.len().to_string()) };
            let mut c = column![self.stand_zeile(eigen("flatpak"), t("Flatpak-Programme"), zeile(zahl, wann), self.lage(warten), Some("flatpak"))];
            if self.offen.contains("flatpak") {
                let mut l: Vec<El<'_>> = apps.iter().map(|x| {
                    let neu = n.and_then(|n| n.flatpaks.iter().find(|f| f.kennung == x.kennung && f.ort == x.ort));
                    let a = d.mit_paket(&x.kennung);
                    let name = a.map_or(if x.name.is_empty() { x.kennung.as_str() } else { x.name.as_str() }, |a| a.name.as_str());
                    let alt = if x.version.is_empty() { t("Installiert").to_string() } else { x.version.clone() };
                    let version = match neu { Some(f) if f.version.is_empty() || f.version == x.version => format!("{alt} → {}", t("Neue Version")), Some(f) => format!("{alt} → {}", f.version), None => alt };
                    self.kleine_zeile(Some(symbol(self, a.map_or(x.kennung.as_str(), |a| a.id.as_str()), name, 24.0)), name, version, neu.is_some())
                }).collect();
                if grundlagen > 0 { l.push(self.kleine_zeile(None, t("Gemeinsame Grundlagen"), grundlagen.to_string(), false)) }
                c = c.push(self.liste(l));
            }
            v.push(c.into());
        }

        if !d.appimages.is_empty() {
            let zahl = if d.appimages.len() == 1 { t("1 Programm").into() } else { tf("{} Programme", &d.appimages.len().to_string()) };
            let mut c = column![self.stand_zeile(eigen("appimage"), "AppImages", zeile(zahl, wann), self.lage(n.map(|n| n.appimages.len())), Some("appimages"))];
            if self.offen.contains("appimages") { c = c.push(self.liste(d.appimages.iter().map(|e| {
                let version = match (&e.neu, e.darf_auto()) { (Some(x), _) => format!("{} → {}", e.version, x.version), (None, false) => format!("{} · {}", e.version, t("ohne Updates")), _ if !e.ohne.is_empty() => format!("{} · {}", e.version, tf("{} gibt es nicht als AppImage", &e.ohne)), _ => e.version.clone() };
                self.kleine_zeile(Some(symbol(self, &e.id, &e.name, 24.0)), &e.name, version, e.neu.is_some())
            }).collect())) }
            v.push(c.into());
        }

        let fest = n.map(|n| &n.firmware);
        match fest {
            Some(x) if x.geraete.is_empty() => v.push(self.stand_zeile(eigen("firmware"), t("Firmware"), t("Keine Firmware-Updates nötig").into(), self.lage(Some(0)), None)),
            Some(x) => {
                let zahl = if x.geraete.len() == 1 { t("1 Gerät").into() } else { tf("{} Geräte", &x.geraete.len().to_string()) };
                let kopf = if x.updates.is_empty() { format!("{}: {}", t("Keine Firmware-Updates nötig"), zahl) } else { zahl };
                let mut c = column![self.stand_zeile(eigen("firmware"), t("Firmware"), zeile(kopf, x.geprueft), self.lage(Some(x.updates.len())), Some("firmware"))];
                if self.offen.contains("firmware") { c = c.push(self.liste(x.geraete.iter().map(|g| self.kleine_zeile(None, &firmware_name(&g.name), g.version.clone(), false)).collect())) }
                v.push(c.into());
            }
            None => v.push(self.stand_zeile(eigen("firmware"), t("Firmware"), t("BIOS, Laufwerke und angeschlossene Geräte").into(), self.lage(None), None)),
        }
        v.extend(self.treiber_zeile());
        v.extend(self.kwin_zeilen());
        v.push(self.stand_zeile(eigen("glocke"), t("An Updates erinnern"), t(if self.aussehen.erinnern { "Meldet neue Updates und fragt beim Ausschalten, ob sie gleich eingespielt werden sollen" } else { "Ausgeschaltet: Updates werden nicht gemeldet, und der PC schaltet ohne Nachfrage aus" }).into(), self.schalter(self.aussehen.erinnern, Message::Erinnern), None));
        column![txt(t("Das wird geprüft"), 18.0, p.text, *FETT), block(p, v)].spacing(12).into()
    }

    /// Nur mit Karte von NVIDIA
    fn treiber_zeile(&self) -> Option<El<'_>> {
        let x = self.daten.treiber.as_ref()?;
        let s = &x.stand;
        let lage = if !x.an { t("Ausgeschaltet: Neue Serien kommen nicht von selbst").into() } else { match s.lage {
            Lage::Unbekannt => t("Wird bald zum ersten Mal geprüft").into(), Lage::Aktuell => t("Neuster passender Treiber").into(), Lage::Bereit => t("Neuer Treiber wird im Hintergrund eingespielt").into(),
            Lage::Wartet => tf("Neuster passender Treiber. Serie {} folgt, sobald sie zum Kernel passt", &s.wartet.map(|w| w.to_string()).unwrap_or_default()),
            Lage::Eingespielt => tf("Version {} ist nach dem Neustart aktiv", &s.neu.as_ref().map_or(x.version.clone(), |n| n.1.clone())),
            Lage::Frei => t("Diese Karte läuft mit dem freien Treiber von Linux").into(), Lage::Akku => t("Wartet auf das Netzteil").into(), Lage::Getaktet => t("Wartet auf eine Verbindung ohne Datenlimit").into(),
            Lage::KeinPlatz => t("Zu wenig Speicherplatz für den neuen Treiber").into(), Lage::KeinNetz => t("Beim letzten Mal ohne Internet").into(), Lage::Fehler => t("Der letzte Versuch ging nicht, der bisherige Treiber bleibt").into(),
        } };
        let mut unter = vec![lage, zeitpunkt((s.geprueft > 0).then(|| std::time::UNIX_EPOCH + std::time::Duration::from_secs(s.geprueft)))];
        // Wartet er auf den Neustart, steht die Nummer schon im Satz
        if !x.version.is_empty() && !(x.an && s.lage == Lage::Eingespielt) { unter.insert(0, tf("Version {}", &x.version)) }
        Some(self.stand_zeile(eigen("grafik"), t("NVIDIA-Treiber automatisch aktuell halten"), unter.join(" · "), self.schalter(x.an, Message::TreiberAuto), None))
    }

    /// Abgeschlossenes KWin: ob neue Fassungen von selbst kommen, und welche ab der nächsten Anmeldung läuft
    fn kwin_zeilen(&self) -> Vec<El<'_>> {
        use kwin::Lage::*;
        let p = self.p;
        let Some(k) = &self.daten.kwin else { return Vec::new() };
        let lage = if !k.an { t("Ausgeschaltet: Neue Fassungen kommen nicht von selbst") } else { match k.stand.lage {
            Unbekannt => t("Wird bald zum ersten Mal geprüft"), Aktuell => t("Neuste Fassung"), Bereit => t("Neue Fassung wird im Hintergrund eingespielt"), KeineQuelle => t("Noch keine Adresse für neue Fassungen eingetragen"),
            Untauglich => t("Die neuste Fassung startet auf diesem Computer nicht, eine andere bleibt"), Akku => t("Wartet auf das Netzteil"), Getaktet => t("Wartet auf eine Verbindung ohne Datenlimit"),
            KeinPlatz => t("Zu wenig Speicherplatz für die neue Fassung"), Quelle => t("Die Quelle antwortete nicht richtig, die bisherige Fassung bleibt"), KeinNetz => t("Beim letzten Mal ohne Internet"), Fehler => t("Der letzte Versuch ging nicht, die bisherige Fassung bleibt"),
        } };
        let auto = [lage.to_string(), zeitpunkt((k.stand.geprueft > 0).then(|| std::time::UNIX_EPOCH + std::time::Duration::from_secs(k.stand.geprueft)))].join(" · ");
        // Zwei Ausgaben derselben Nummer unterscheidet nur die Zahl dahinter
        let name = |n: &str| if n == kwin::SYSTEM { tf("{} (System)", &k.system) } else { let x = n.split('-').next().unwrap_or(n); if k.da.iter().filter(|f| f.plasma() == x).count() > 1 { n.into() } else { x.to_string() } };
        let naechste = k.naechste();
        let unter = if naechste == k.laeuft { tf("{} läuft", &name(&k.laeuft)) } else { format!("{} · {}", tf("{} läuft", &name(&k.laeuft)), tf("Ab der nächsten Anmeldung {}", &name(&naechste))) };
        let mut c = column![self.stand_zeile(eigen("fenster"), t("Fassung von KWin"), unter, luft(0.0), Some("kwin"))];
        if self.offen.contains("kwin") {
            let gewaehlt = k.buch.wahl.as_deref();
            let zeile = |wahl: Option<&str>, titel: String| -> El<'_> {
                let sperre = wahl.and_then(|w| k.buch.gesperrt(w, &k.umfeld));
                let dazu = match sperre { Some(Sperre::Start) => t("Liess sich nicht starten"), Some(Sperre::Abgebrochen) => t("Der Computer blieb beim Start stehen"), Some(Sperre::Abstuerze) => t("Mehrmals abgestürzt"), None if wahl == Some(k.laeuft.as_str()) => t("Läuft gerade"), None => "" };
                let da = gewaehlt == wahl && sperre.is_none();
                let rechts: El<'_> = if da { row![zeichnung(zeichen::HAKEN, p.gut, 16, 2.6), einzeilig(t("Gewählt"), 14.0, p.matt, *MITTEL)].spacing(8).align_y(Alignment::Center).height(34.0).into() }
                    else { crate::ansicht::klein(t(if sperre.is_some() { "Nochmals versuchen" } else { "Wählen" }), stil::neben(p), Message::KwinWahl(wahl.map(str::to_string))) };
                row![column![txt(titel, 14.0, p.text, *MITTEL)].push((!dazu.is_empty()).then(|| txt(dazu, 13.0, if sperre.is_some() { p.warn } else { p.matt }, *SCHRIFT))).spacing(1).width(Fill), rechts].spacing(12).align_y(Alignment::Center).into()
            };
            let mut l: Vec<El<'_>> = Vec::new();
            if k.neu {
                l.push(zeile(None, t("Immer die neuste").into()));
                l.extend(k.da.iter().map(|f| zeile(Some(&f.name), name(&f.name))));
                l.push(zeile(Some(kwin::SYSTEM), name(kwin::SYSTEM)));
            } else { l.push(txt(t("Melden Sie sich ab und wählen Sie unten auf dem Anmeldebildschirm „Normaler Desktop“. Danach stehen hier die Fassungen zur Wahl."), 14.0, p.matt, *SCHRIFT)) }
            c = c.push(self.liste(l));
        }
        vec![c.into(), self.stand_zeile(eigen("teile"), t("KWin automatisch aktuell halten"), auto, self.schalter(k.an, Message::KwinAuto), None)]
    }

    /// Was soll aktualisiert werden: alles, nur System und Apps oder nur die Firmware? Mit Anzahl, Grösse und geschätzter Dauer
    pub fn umfang_wahl(&self, frei: bool) -> Option<El<'_>> {
        let p = self.p; let n = self.neues.as_ref().filter(|n| n.zahl() > 0)?; let breit = self.innen() > 780.0;
        let karte = |u: Umfang, bild: &'static str, titel: &'static str, was: &'static str| -> El<'_> {
            let zahl = n.zahl_von(u); let b = n.laden_von(u); let da = zahl > 0;
            let menge = if zahl == 1 { t("1 Update").to_string() } else { tf("{} Updates", &zahl.to_string()) };
            let zeile = if !da { t("Alles ist aktuell").to_string() } else if b > 0 { format!("{menge}, {}", groesse(b)) } else { menge };
            let zeit = if da { tf("Dauert {}", &worte(n.teile(u).summe())) } else { String::new() };
            let k = knopf(t("Aktualisieren"), if u == Umfang::Alles { stil::haupt(p) } else { stil::neben(p) }, (frei && da).then_some(Message::Umfang(u)));
            let kopf = row![image(bild::eigenes(bild, 40)).width(40.0).height(40.0).opacity(sichtbar() * if da { 1.0 } else { 0.45 }), column![txt(titel, 16.0, if da { p.text } else { p.matt }, *FETT), txt(was, 13.0, p.matt, *SCHRIFT)].spacing(1).width(Fill)].spacing(14).align_y(Alignment::Center);
            let zahlen = column![txt(zeile, 14.0, if da { p.text } else { p.matt }, *MITTEL)].push(da.then(|| row![zeichnung(zeichen::UHR, p.matt, 15, 2.0), txt(zeit, 14.0, p.matt, *SCHRIFT)].spacing(7).align_y(Alignment::Center))).spacing(4);
            if breit { container(column![kopf, zahlen, space::vertical(), k].spacing(14)).padding(18).width(Fill).height(194.0).style(stil::karte(p)).into() }
            else { container(row![column![kopf, zahlen].spacing(10).width(Fill), k].spacing(16).align_y(Alignment::Center)).padding(18).width(Fill).style(stil::karte(p)).into() }
        };
        let v = vec![karte(Umfang::Alles, "suisoftware", t("Alles"), t("System, Apps und Firmware")), karte(Umfang::System, "k-system", t("System und Apps"), t("Alles ausser Firmware")), karte(Umfang::Firmware, "firmware", t("Nur Firmware"), t("BIOS, Laufwerke und Geräte"))];
        let wahl: El<'_> = if breit { row(v).spacing(14).into() } else { column(v).spacing(12).into() };
        Some(column![txt(t("Was möchten Sie aktualisieren?"), 18.0, p.text, *FETT), wahl].spacing(12).into())
    }
    /// Anstehende Firmware, getrennt von allem anderen: Jedes Gerät lässt sich auch einzeln erneuern
    pub fn firmware_updates(&self) -> Option<El<'_>> {
        let p = self.p;
        let v = &self.neues.as_ref()?.firmware.updates;
        if v.is_empty() { return None }
        let breit = self.innen() > 560.0;
        let zeilen = v.iter().map(|u| {
            let version = if u.alt.is_empty() { u.neu.clone() } else { format!("{} → {}", u.alt, u.neu) };
            let r = row![eigen("firmware"), column![txt(firmware_name(&u.name), 15.0, p.text, *FETT), txt(if breit { u.hersteller.clone() } else { version.clone() }, 13.0, p.matt, *SCHRIFT)].spacing(2).width(Fill)].push(breit.then(|| einzeilig(kuerzen(&version, 34), 15.0, p.matt, *SCHRIFT))).push(breit.then(|| einzeilig(mb(u.groesse), 15.0, p.matt, *SCHRIFT)));
            container(r.push(knopf(t("Installieren"), stil::neben(p), self.laeuft.is_none().then(|| Message::Firmware(u.clone())))).spacing(20).align_y(Alignment::Center)).padding([13.0, 20.0]).into()
        }).collect();
        Some(column![txt(t("Firmware"), 18.0, p.text, *FETT), hinweis(p, zeichen::INFO, t("Firmware steckt in den Geräten selbst").into(), t("Zum Beispiel im BIOS, in der SSD oder im Dock. Lassen Sie beim Aktualisieren das Netzteil angeschlossen; oft ist danach ein Neustart nötig.").into(), None), block(p, zeilen)].spacing(12).into())
    }
    pub fn firmware_frage<'a>(&self, u: &[Update], akku: bool, alles: bool) -> (String, Vec<El<'a>>, Vec<El<'a>>) {
        let p = self.p;
        let mut v = vec![crate::ansicht::punkt(p, if akku { Some(false) } else { None }, t(if akku { "Netzteil fehlt" } else { "Netzteil angeschlossen lassen" }).into(), t(if akku { "Schliessen Sie zuerst das Netzteil an. Mit Akku wird zur Sicherheit nichts eingespielt." } else { "Schalten Sie den Computer nicht aus, solange die Firmware geschrieben wird." }).into())];
        if u.iter().any(|u| u.neustart) { v.push(crate::ansicht::punkt(p, None, t("Neustart nötig").into(), t("Eingespielt wird sie beim nächsten Neustart. Das kann ein paar Minuten dauern.").into())) }
        if u.iter().any(|u| u.start) { v.push(crate::ansicht::punkt(p, Some(false), t("Halten Sie Ihr Passwort bereit").into(), t("Danach kann der Computer beim Einschalten einmal nach dem Passwort für die Verschlüsselung fragen, auch wenn er sich sonst von selbst oder mit dem Fingerabdruck entsperrt. Mit dem Passwort kommen Sie immer hinein.").into())) }
        let titel = if alles { t("Alles aktualisieren, auch die Firmware?").into() } else if let [u] = u { tf("{} aktualisieren?", &firmware_name(&u.name)) } else { t("Firmware aktualisieren?").into() };
        let mut k = vec![knopf(t("Abbrechen"), stil::neben(p), Some(Message::DialogZu))];
        // Ohne Netzteil geht wenigstens der Rest
        k.push(if alles && akku { knopf(t("Nur System und Apps"), stil::haupt(p), Some(Message::Umfang(Umfang::System))) } else { knopf(t(if alles { "Aktualisieren" } else { "Installieren" }), stil::haupt(p), (!akku).then_some(Message::FirmwareJa)) });
        (titel, v, k)
    }
}
