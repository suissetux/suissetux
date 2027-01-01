// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Seiten rund ums Netz: Übersicht, Kabel, WLAN, VPN und Proxy, dazu der Dialog, der eine Verbindung einstellt.
//! Vorne steht nur, was man oft braucht; alles Weitere liegt hinter „Bearbeiten“.
use crate::{app::*, daten::*, dienste::proxy::{self, Art as Proxyart, Proxy}, netz::{self, Angaben, Art, Band, Blatt, Eap, Innen, Ip, MAGISCH, Mac, Pruefung, Schutz, Weg}, stil::{self, mittel}, t, teile::{Bau, El}, texte::tf, zeichen};
use iced::{Alignment::Center, Fill, Task, widget::{Column, column, container, image, row, scrollable, space, text, text_input}, widget::image::Handle};

/// Dateien für die Anmeldung mit Zertifikat
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Datei { Ca, Zertifikat, Schluessel }
/// Textfelder im Dialog; `true` = IPv6
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zeile { Name, Ssid, Wort, Konto, Anonym, Firmenwort, Domaene, Schluesselwort, Ziel, Netze, Wach, Port, Apn, Mobilkonto, Mobilwort, Pin, Mac, Bssid, Mtu, Adressen(bool), Gateway(bool), Dns(bool), Suche(bool), Routen(bool), Kennung }
/// Auswahllisten im Dialog
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liste { Weg(bool), Getaktet, Dot, Geraet, Mac, Wecken, Tempo, Band, Sparen, Schutz, Eap, Innen, Pruefung, Privat }
#[derive(Clone, Debug)]
pub enum Nm { Bearbeiten(String), Neu(Box<Angaben>), Blatt(Blatt), Text(Zeile, Geheim), Angaben(Box<Angaben>), Mehr, Zeigen, /// Alle gespeicherten Netze zeigen
    Alle, Kopieren(String), Behalten, Band(Band), Proxy(Box<Proxy>), /// 0 bis 7: PAC, HTTP, Port, HTTPS, Port, SOCKS, Port, Ausnahmen
    Proxytext(u8, String), Gleich, Proxyfertig }
/// Verbindung im Dialog: wie sie war und wie sie werden soll
#[derive(Clone, Debug)]
pub struct Formular { /// `None`: Sie wird neu angelegt
    pub pfad: Option<String>, pub vor: Angaben, pub neu: Angaben, pub blatt: Blatt, mehr: bool, zeigen: bool, pub laeuft: bool, pub fehler: Option<&'static str> }
/// Was die Seiten sich merken, solange das Fenster offen ist
#[derive(Clone, Debug, Default)]
pub struct Ansicht { pub alle: bool, /// Geänderter, noch nicht angewendeter Proxy
    pub proxy: Option<Proxy>, pub gleich: Option<bool>, pub proxyfehler: Option<&'static str>, /// Name der Verbindung, deren Änderung man zurücknehmen kann
    pub zurueck: Option<String> }

macro_rules! stelle { ($a:ident, $z:expr, $als:ident, $($m:tt)*) => { match $z {
    Zeile::Name => Some(& $($m)* $a.name), Zeile::Ssid => Some(& $($m)* $a.ssid), Zeile::Wort => Some(& $($m)* $a.wort.0), Zeile::Konto => Some(& $($m)* $a.firma.konto), Zeile::Anonym => Some(& $($m)* $a.firma.anonym), Zeile::Firmenwort => Some(& $($m)* $a.firma.wort.0), Zeile::Domaene => Some(& $($m)* $a.firma.domaene), Zeile::Schluesselwort => Some(& $($m)* $a.firma.schluesselwort.0),
    Zeile::Ziel => $a.gegen.$als().map(|g| & $($m)* g.ziel), Zeile::Netze => $a.gegen.$als().map(|g| & $($m)* g.netze), Zeile::Wach => $a.gegen.$als().map(|g| & $($m)* g.wach), Zeile::Port => Some(& $($m)* $a.port), Zeile::Apn => Some(& $($m)* $a.apn), Zeile::Mobilkonto => Some(& $($m)* $a.konto), Zeile::Mobilwort => Some(& $($m)* $a.mobilwort.0), Zeile::Pin => Some(& $($m)* $a.pin.0),
    Zeile::Mac => Some(& $($m)* $a.mac_eigen), Zeile::Bssid => Some(& $($m)* $a.bssid), Zeile::Mtu => Some(& $($m)* $a.mtu), Zeile::Kennung => Some(& $($m)* $a.v4.kennung),
    Zeile::Adressen(s) => Some(if s { & $($m)* $a.v6.adressen } else { & $($m)* $a.v4.adressen }), Zeile::Gateway(s) => Some(if s { & $($m)* $a.v6.gateway } else { & $($m)* $a.v4.gateway }), Zeile::Dns(s) => Some(if s { & $($m)* $a.v6.dns } else { & $($m)* $a.v4.dns }), Zeile::Suche(s) => Some(if s { & $($m)* $a.v6.suche } else { & $($m)* $a.v4.suche }), Zeile::Routen(s) => Some(if s { & $($m)* $a.v6.routen } else { & $($m)* $a.v4.routen }),
} } }
fn lesen(a: &Angaben, z: Zeile) -> &str { let w: Option<&String> = stelle!(a, z, as_ref,); w.map_or("", String::as_str) }
fn schreiben(a: &mut Angaben, z: Zeile, s: String) { let w: Option<&mut String> = stelle!(a, z, as_mut, mut); if let Some(w) = w { *w = s } }

impl Formular {
    pub fn aendern(pfad: String, a: Angaben) -> Self { Self { pfad: Some(pfad), vor: a.clone(), neu: a, blatt: Blatt::Allgemein, mehr: false, zeigen: false, laeuft: false, fehler: None } }
    pub fn neu(a: Angaben) -> Self { Self { pfad: None, blatt: if a.art == Art::Kabel { Blatt::Allgemein } else { Blatt::Zugang }, vor: Angaben::leer(a.art), neu: a, mehr: false, zeigen: false, laeuft: false, fehler: None } }
    fn blaetter(&self) -> Vec<(Blatt, &'static str)> { let mut v = vec![(Blatt::Allgemein, "Allgemein"), (Blatt::Zugang, "Zugang"), (Blatt::V4, "IPv4"), (Blatt::V6, "IPv6"), (Blatt::Geraet, "Gerät")]; v.retain(|b| match self.neu.art { Art::Kabel | Art::Wlan => true, Art::Mobil | Art::WireGuard => b.0 != Blatt::Geraet, Art::Vpn => !matches!(b.0, Blatt::Zugang | Blatt::Geraet) }); v }
    /// Feld, in dem man zuerst tippt
    fn erstes(&self) -> Zeile { match (self.blatt, self.neu.art) { (Blatt::Zugang, Art::Wlan) => if !self.neu.ssid.is_empty() { if self.neu.schutz == Schutz::Firma { Zeile::Konto } else { Zeile::Wort } } else { Zeile::Ssid }, (Blatt::Zugang, Art::Mobil) => Zeile::Apn, (Blatt::Zugang, Art::WireGuard) => Zeile::Ziel, (Blatt::Zugang, _) => Zeile::Konto, (Blatt::V4, _) => Zeile::Adressen(false), (Blatt::V6, _) => Zeile::Adressen(true), (Blatt::Geraet, _) => Zeile::Mtu, _ => Zeile::Name } }
}
/// Bild zum Abfotografieren, immer dunkel auf weiss mit dem Rand, den Handys brauchen
pub fn strichbild(s: &str) -> Option<Handle> {
    let q = qrcode::QrCode::new(s.as_bytes()).ok()?; let (n, k, f) = (q.width(), 8usize, q.to_colors()); let b = (n + 8) * k; let mut p = vec![255u8; b * b * 4];
    for y in 0..n * k { for x in 0..n * k { if f[y / k * n + x / k] == qrcode::Color::Dark { let i = ((y + 4 * k) * b + x + 4 * k) * 4; p[i..i + 3].fill(0) } } } Some(Handle::from_rgba(b as u32, b as u32, p))
}
pub fn zahl(n: f64) -> String { let s = if n >= 100.0 || n.fract().abs() < 0.05 { format!("{n:.0}") } else { format!("{n:.1}") }; if kern::sprache::kuerzel() == "en" { s } else { s.replace('.', ",") } }
/// 1000 → „1 Gbit/s“
pub fn tempo(mbit: u32) -> String { if mbit >= 1000 { format!("{} Gbit/s", zahl(mbit as f64 / 1000.0)) } else { format!("{mbit} Mbit/s") } }
fn menge(b: u64) -> String { let b = b as f64; let (w, e) = if b >= 1e12 { (b / 1e12, "TB") } else if b >= 1e9 { (b / 1e9, "GB") } else if b >= 1e6 { (b / 1e6, "MB") } else { (b / 1e3, "kB") }; format!("{} {}", zahl(w), t(e)) }
fn standname(s: Netzstand) -> &'static str { t(match s { Netzstand::Aus => "Nicht verfügbar", Netzstand::KeinKabel => "Kein Kabel eingesteckt", Netzstand::Getrennt => "Getrennt", Netzstand::Verbindet => "Wird verbunden …", Netzstand::Verbunden => "Verbunden" }) }
fn wegname(w: Weg, v6: bool) -> &'static str { t(match w { Weg::Auto if v6 => "Automatisch", Weg::Auto => "Automatisch (DHCP)", Weg::NurAdresse => "Automatisch, eigene DNS-Server", Weg::Hand => "Von Hand", Weg::Lokal => "Nur im eigenen Netz (Link-Local)", Weg::Geteilt => "Mit anderen Geräten teilen", Weg::Aus => "Aus" }) }
/// Leeres Feld: Das Muster darin soll niemand für einen Eintrag halten
fn beispiel(s: &str) -> String { if s.is_empty() { String::new() } else { tf("z. B. {n}", &[("{n}", s)]) } }
fn n(m: Nm) -> Message { Message::Netz(m) }
fn proxywort(p: &Proxy) -> String { match p.art { Proxyart::Kein => t("Kein Proxy").into(), Proxyart::Pac => p.pac.clone(), Proxyart::Anders => t("Von einem anderen Programm eingestellt").into(), Proxyart::Hand => { let x = [&p.http, &p.https, &p.socks].into_iter().find(|x| !x.0.is_empty()).unwrap_or(&p.http); format!("{}:{}", x.0, x.1) } } }

impl App {
    fn dauert(&self, w: &str) -> bool { self.warten.iter().any(|x| x == w) }
    /// „Verbunden · 192.168.1.20 · 1 Gbit/s“
    fn kurz(&self, g: &Netzgeraet) -> String {
        if self.dauert(&g.pfad) { return t("Einen Augenblick …").into() } let mut s = standname(g.stand).to_string(); if g.stand == Netzstand::Verbunden { if !g.ssid.is_empty() { s = tf("Verbunden mit {n}", &[("{n}", &g.ssid)]) }
        if !g.adresse().is_empty() { s += &format!(" · {}", g.adresse()) }
        if g.tempo > 0 { s += &format!(" · {}", tempo(g.tempo)) } } s
    }
    fn geraeteschalter<'a>(&self, b: Bau, g: &Netzgeraet) -> Option<El<'a>> { let an = matches!(g.stand, Netzstand::Verbindet | Netzstand::Verbunden); (an || g.stand == Netzstand::Getrennt).then(|| b.schalter(an, Message::Tat(Tat::GeraetAn(g.pfad.clone(), !an)))) }
    /// Erste Zeile jeder Seite, solange sich die letzte Änderung zurücknehmen lässt
    fn rueckweg<'a>(&'a self, b: Bau) -> Option<El<'a>> { let name = self.netzi.zurueck.as_ref()?; Some(b.karte(vec![b.zeile_mit(Some(zeichen::UHR), tf("„{n}“ ist geändert", &[("{n}", name)]), t("Geht etwas nicht, holt „Rückgängig“ die alten Angaben zurück"), b.knoepfe(vec![b.knopf("Rückgängig", Message::Tat(Tat::NetzZurueck)), b.haupt("Behalten", Some(n(Nm::Behalten)))]), None)])) }
    fn stumm<'a>(&'a self, b: Bau) -> El<'a> { b.karte(vec![b.zeile_mit(Some(zeichen::INFO), t("Der Netzwerkdienst antwortet nicht"), t("Er startet normalerweise von selbst neu. Hilft das nicht, den PC neu starten"), space(), None)]) }

    // ------------------------------------------------------------------ Übersicht
    pub(crate) fn internet<'a>(&'a self, b: Bau, x: &'a Netz) -> Vec<El<'a>> {
        let mut aus: Vec<El> = self.rueckweg(b).into_iter().collect(); let verbunden = [&x.kabel, &x.wlan, &x.mobil].iter().any(|v| v.iter().any(|g| g.stand == Netzstand::Verbunden));
        if !x.da { aus.push(self.stumm(b)) } else {
            let stand = if !x.an { "Alles ist aus: Kabel, WLAN, VPN und Hotspot" } else { match x.internet { 2 => "Dieses Netz verlangt zuerst eine Anmeldung im Browser", 3 if verbunden => "Verbunden, aber vielleicht ohne Internet", _ if verbunden => "Mit dem Internet verbunden", _ => "Nicht verbunden" } };
            let mut z = vec![b.zeile_mit(Some(zeichen::GLOBUS), t("Netzwerk"), t(stand), b.schalter(x.an, Message::Tat(Tat::NetzAn(!x.an))), Some("Netzwerk"))]; if x.an && x.internet == 2 { z.push(b.zeile("Anmeldeseite", t("Zum Beispiel im Hotel oder im Zug"), b.haupt("Öffnen", Some(Message::Tat(Tat::Anmeldeseite))))) } aus.push(b.karte(z));
        }
        if x.da && x.an {
            let mut z = vec![]; let mehrere = x.kabel.len() > 1;
            for g in &x.kabel { z.push(b.geht_zu_mit("Kabel", if mehrere { format!("{} ({})", t("Kabel"), g.name) } else { t("Kabel").into() }, self.kurz(g), zeichen::KABEL, Message::Zu(Seite::Kabel), self.geraeteschalter(b, g))) }
            if !x.wlan.is_empty() { let unter = if x.wlan_gesperrt { t("Mit einer Taste am Gerät ausgeschaltet").to_string() } else if !x.wlan_an { t("Aus").into() } else { x.wlan.iter().max_by_key(|g| (g.stand == Netzstand::Verbunden, g.stand == Netzstand::Verbindet)).map(|g| if g.stand == Netzstand::Getrennt { t("Nicht verbunden").into() } else { self.kurz(g) }).unwrap_or_default() }; z.push(b.geht_zu_mit("WLAN", t("WLAN"), unter, zeichen::WLAN, Message::Zu(Seite::Wlan), (!x.wlan_gesperrt).then(|| b.schalter(x.wlan_an, Message::Tat(Tat::WlanAn(!x.wlan_an)))))) }
            if let Some(g) = x.mobil.first() { let an = x.mobil_an && matches!(g.stand, Netzstand::Verbindet | Netzstand::Verbunden); let unter = if self.dauert("mobil") { t("Einen Augenblick …").to_string() } else if g.pin { t("Die SIM-Karte braucht die richtige PIN").into() } else if !x.mobil_an { t("Aus").into() } else if g.anbieter.is_empty() { self.kurz(g) } else { format!("{} · {}", g.anbieter, self.kurz(g)) };
                let bearbeiten = match x.von(Art::Mobil).next() { Some(v) => n(Nm::Bearbeiten(v.pfad.clone())), None => n(Nm::Neu(Box::new(Angaben { name: t("Mobilfunk").into(), ..Angaben::neu(Art::Mobil) }))) }; z.push(b.zeile_mit(Some(zeichen::MOBIL), t("Mobilfunk"), unter, b.knoepfe(vec![b.knopf("Bearbeiten", bearbeiten), b.schalter(an, Message::Tat(Tat::MobilAn(!an)))]), Some("Mobilfunk"))) }
            let vpn: Vec<&Verbindung> = x.verbindungen.iter().filter(|v| matches!(v.art, Art::WireGuard | Art::Vpn)).collect(); let laeuft = vpn.iter().find(|v| v.an); let namen: Vec<&str> = vpn.iter().filter(|v| v.an).map(|v| v.name.as_str()).chain(x.fremdvpn.iter().map(|f| f.vpn.name.as_str())).collect(); let unter = match (namen.is_empty(), vpn.len()) { (false, _) => tf("Verbunden mit {n}", &[("{n}", &namen.join(", "))]), (true, 0) => t("Noch nicht eingerichtet").into(), _ => t("Aus").into() };
            // Mit genau einem VPN reicht hier der Schalter; bei mehreren wählt man auf der Seite
            let schalter = if namen.len() > 1 || !x.fremdvpn.is_empty() { None } else { laeuft.or(if vpn.len() == 1 { vpn.first() } else { None }) }.map(|v| b.schalter(v.an, Message::Tat(Tat::VpnAn(v.pfad.clone(), !v.an)))); z.push(b.geht_zu_mit("VPN", t("VPN"), unter, zeichen::VPN, Message::Zu(Seite::Vpn), schalter)); aus.push(b.karte(z));
            let mut z = vec![]; if x.kann_hotspot { let an = x.hotspot.as_ref().is_some_and(|h| h.an); let unter = if self.dauert("hotspot") { t("Einen Augenblick …").to_string() } else { match &x.hotspot { Some(h) if h.an => tf("Andere Geräte finden ihn als „{n}“", &[("{n}", &h.name)]), _ => t("Andere Geräte über diesen PC ins Internet bringen").into() } };
                let um = if x.hotspot.is_some() { Tat::HotspotAn(!an) } else { Tat::HotspotLesen }; z.push(b.zeile_mit(Some(zeichen::HOTSPOT), t("Hotspot"), unter, b.knoepfe(vec![b.knopf("Einrichten", Message::Tat(Tat::HotspotLesen)), b.schalter(an, Message::Tat(um))]), Some("Hotspot"))) }
            if !z.is_empty() { aus.push(b.karte(z)) }
        }
        let mut z = vec![]; if x.da && let Some(an) = x.flug { z.push(b.zeile_mit(Some(zeichen::FLUG), t("Flugmodus"), t("Schaltet WLAN, Mobilfunk und Bluetooth zusammen aus"), b.schalter(an, Message::Tat(Tat::Flugmodus(!an))), Some("Flugmodus"))) }
        z.push(b.geht_zu_mit("Proxy", t("Proxy"), proxywort(&x.proxy), zeichen::GLOBUS, Message::Zu(Seite::Proxy), None)); let name = crate::dienste::system::netzname(&x.rechner);
        z.push(b.zeile_mit(Some(zeichen::PC), t("Name im Netzwerk"), if name.is_empty() { x.rechner.clone() } else { name }, b.knopf("Umbenennen", Message::Oeffnen(Dialog::Name { text: x.rechner.clone() })), Some("Name im Netzwerk"))); aus.push(b.karte(z)); aus
    }
    /// Alles über eine laufende Verbindung
    fn einzelheiten<'a>(&'a self, b: Bau, g: &'a Netzgeraet) -> El<'a> {
        let mut z: Vec<(&'static str, String)> = vec![]; let mut dazu = |k: &'static str, w: String| if !w.is_empty() { z.push((k, w)) };
        dazu("Adresse (IPv4)", g.v4.join("\n")); dazu("Adresse (IPv6)", g.v6.join("\n")); dazu("Gateway", g.gateway.join("\n")); dazu("DNS-Server", g.dns.join("\n")); if g.tempo > 0 { dazu("Tempo", tempo(g.tempo)) }
        if let Some((band, k)) = netz::kanal(g.mhz) { dazu("Band und Kanal", tf("{a}, Kanal {n}", &[("{a}", band), ("{n}", &k.to_string())])); dazu("Signal", format!("{} %", g.signal)); dazu("Sender (BSSID)", g.bssid.clone()) }
        dazu("Kennung (MAC)", g.mac.clone()); if let Some((r, s)) = g.daten { dazu("Übertragen", tf("{a} empfangen, {b} gesendet", &[("{a}", &menge(r)), ("{b}", &menge(s))])) } dazu("Name im System", g.name.clone());
        let zeilen = z.into_iter().map(|(k, w)| row![container(b.matt(t(k), 13.5)).width(if b.eng { 130.0 } else { 200.0 }), b.txt(w, 14.0).width(Fill)].spacing(12)); let mut c = Column::new().spacing(9); for r in zeilen { c = c.push(r) } container(c).padding([14, 20]).width(Fill).into()
    }
    fn verbunden<'a>(&'a self, b: Bau, g: &'a Netzgeraet) -> Option<El<'a>> {
        if g.stand != Netzstand::Verbunden { return None } let mut k = vec![]; if !g.adresse().is_empty() { k.push(b.knopf("Adresse kopieren", n(Nm::Kopieren(g.adresse().into())))) }
        if !g.verb.is_empty() { k.push(b.knopf("Bearbeiten", n(Nm::Bearbeiten(g.verb.clone())))) }
        Some(b.gruppe(t("Einzelheiten"), vec![self.einzelheiten(b, g), container(row![space().width(Fill), b.knoepfe(k)]).padding([10, 20]).into()]))
    }
    // ------------------------------------------------------------------ Kabel
    pub(crate) fn kabel<'a>(&'a self, b: Bau, x: &'a Netz) -> Vec<El<'a>> {
        let mut aus: Vec<El> = self.rueckweg(b).into_iter().collect(); if !x.da { aus.push(self.stumm(b)); return aus }
        if !x.an { aus.push(b.karte(vec![b.zeile("Netzwerk", t("Alles ist aus: Kabel, WLAN, VPN und Hotspot"), b.schalter(false, Message::Tat(Tat::NetzAn(true))))])); return aus } let mehrere = x.kabel.len() > 1;
        if x.kabel.is_empty() { aus.push(b.karte(vec![b.zeile("Kabel", t("Dieser PC hat keinen Netzwerkanschluss"), space())])) }
        for g in &x.kabel { let titel = if mehrere { format!("{} ({})", t("Kabel"), g.name) } else { t("Kabel").into() }; aus.push(b.karte(vec![b.zeile_mit(Some(zeichen::KABEL), titel, self.kurz(g), self.geraeteschalter(b, g).unwrap_or_else(|| space().into()), Some("Kabel"))]));
            if g.stand == Netzstand::Getrennt { aus.push(b.hinweis(t("Getrennt bleibt das Kabel, bis Sie es hier wieder einschalten, neu einstecken oder den PC neu starten"))) } aus.extend(self.verbunden(b, g)) }
        let frei = x.kabel.iter().any(|g| matches!(g.stand, Netzstand::Getrennt | Netzstand::Verbunden)); let mut z = vec![];
        for v in x.von(Art::Kabel) { let mut k = vec![]; if !v.an && frei { k.push(if self.dauert(&v.pfad) { b.still("Verwenden") } else { b.knopf("Verwenden", Message::Tat(Tat::VerbAn(v.pfad.clone()))) }) } k.push(b.knopf("Bearbeiten", n(Nm::Bearbeiten(v.pfad.clone())))); if !v.an { k.push(b.gefahr("Entfernen", Message::Oeffnen(Dialog::VerbWeg { pfad: v.pfad.clone(), name: v.name.clone() }))) } z.push(b.zeile_mit(None, v.name.as_str(), self.benutzt(v), b.knoepfe(k), None)) }
        z.push(b.zeile("Neue Kabelverbindung", t("Zum Beispiel mit fester Adresse für ein anderes Netz"), b.knopf("Anlegen", n(Nm::Neu(Box::new(Angaben { name: self.freier_name(x), ..Angaben::neu(Art::Kabel) })))))); aus.push(b.gruppe(t("Gespeicherte Verbindungen"), z)); aus
    }
    fn benutzt(&self, v: &Verbindung) -> &'static str { t(if self.dauert(&v.pfad) { "Einen Augenblick …" } else if v.an { "Wird gerade benutzt" } else if v.auto { "Verbindet sich von selbst" } else { "Nur von Hand" }) }
    /// „Kabel“, „Kabel 2“ …
    fn freier_name(&self, x: &Netz) -> String { let k = t("Kabel"); (1..).map(|i| if i == 1 { k.to_string() } else { format!("{k} {i}") }).find(|s| !x.verbindungen.iter().any(|v| v.name == *s)).unwrap_or_default() }
    // ------------------------------------------------------------------ WLAN
    pub(crate) fn wlan<'a>(&'a self, b: Bau, x: &'a Netz) -> Vec<El<'a>> {
        let mut aus: Vec<El> = self.rueckweg(b).into_iter().collect(); if !x.da { aus.push(self.stumm(b)); return aus }
        if !x.an { aus.push(b.karte(vec![b.zeile("Netzwerk", t("Alles ist aus: Kabel, WLAN, VPN und Hotspot"), b.schalter(false, Message::Tat(Tat::NetzAn(true))))])); return aus }
        if x.wlan.is_empty() { aus.push(b.karte(vec![b.zeile("WLAN", t("Dieser PC hat kein WLAN"), space())])) } else {
            let unter = if x.wlan_gesperrt { t("Mit einer Taste am Gerät ausgeschaltet") } else if !x.wlan_an { t("Aus") } else if x.netze.is_empty() { t("Suche nach Netzen …") } else { "" }; let mut k = vec![]; if x.wlan_an && !x.wlan_gesperrt { k.push(b.zeichenknopf(zeichen::NEU, Message::Tat(Tat::WlanSuchen))) }
            if !x.wlan_gesperrt { k.push(b.schalter(x.wlan_an, Message::Tat(Tat::WlanAn(!x.wlan_an)))) } let mut z = vec![b.zeile("WLAN", unter, b.knoepfe(k))];
            if x.wlan_an { for w in &x.netze { z.push(self.wlanzeile(b, x, w)) } let neu = Angaben { versteckt: true, schutz: Schutz::Wpa, ..Angaben::neu(Art::Wlan) }; z.push(b.zeile("Verstecktes Netz", t("Mit einem Netz verbinden, das nicht in der Liste steht"), b.knopf("Verbinden", n(Nm::Neu(Box::new(neu)))))) } aus.push(b.karte(z));
            for g in &x.wlan { aus.extend(self.verbunden(b, g)) }
        }
        let v: Vec<&Verbindung> = x.von(Art::Wlan).collect(); if !v.is_empty() {
            let mut z = vec![b.zeile("Gespeicherte Netze", if v.len() == 1 { t("1 Netz").to_string() } else { tf("{n} Netze", &[("{n}", &v.len().to_string())]) }, b.knopf_mit(if self.netzi.alle { "Schliessen" } else { "Zeigen" }, if self.netzi.alle { zeichen::OBEN } else { zeichen::UNTEN }, n(Nm::Alle)))];
            if self.netzi.alle { for v in v { let name = if v.ssid.is_empty() { &v.name } else { &v.ssid }; let k = vec![b.knopf("Teilen", Message::Tat(Tat::WlanWort { pfad: v.pfad.clone(), name: name.clone() })), b.knopf("Bearbeiten", n(Nm::Bearbeiten(v.pfad.clone()))), b.gefahr("Vergessen", Message::Tat(Tat::VerbWeg(v.pfad.clone())))]; z.push(b.zeile_mit(None, v.name.as_str(), self.benutzt(v), b.knoepfe(k), None)) } } aus.push(b.karte(z)) }
        aus
    }
    fn wlanzeile<'a>(&'a self, b: Bau, x: &'a Netz, w: &'a Wlan) -> El<'a> {
        let laeuft = self.dauert(&w.name); let adresse = x.wlan.iter().find(|g| g.ssid == w.name).map_or("", |g| g.adresse());
        let unter = if laeuft { t("Wird verbunden …").to_string() } else if w.aktiv { if adresse.is_empty() { t("Verbunden").into() } else { format!("{} · {adresse}", t("Verbunden")) } } else if w.firma { t("Firmennetz mit Benutzername").into() } else if w.gesichert { t("Gesichert").into() } else { t("Offen, ohne Passwort").into() };
        let mut k = vec![]; if w.bekannt && !b.eng { k.push(b.knopf("Vergessen", Message::Tat(Tat::WlanVergessen(w.name.clone())))) } let verbinden = Message::Tat(Tat::WlanVerbinden(w.name.clone(), None));
        k.push(if laeuft { b.haupt("Verbinden", None) } else if w.aktiv { b.knopf("Trennen", Message::Tat(Tat::WlanTrennen)) } else if w.bekannt || !w.gesichert { b.haupt("Verbinden", Some(verbinden)) } else if w.firma { b.haupt("Verbinden", Some(n(Nm::Neu(Box::new(Angaben { ssid: w.name.clone(), schutz: Schutz::Firma, ..Angaben::neu(Art::Wlan) }))))) } else { b.haupt("Verbinden", Some(Message::Oeffnen(Dialog::Wlan { name: w.name.clone(), wort: Geheim::default() }))) });
        b.zeile_mit(Some(zeichen::wlan(w.staerke)), w.name.as_str(), unter, b.knoepfe(k), None)
    }
    // ------------------------------------------------------------------ VPN
    pub(crate) fn vpn<'a>(&'a self, b: Bau, x: &'a Netz) -> Vec<El<'a>> {
        let mut aus: Vec<El> = self.rueckweg(b).into_iter().collect(); if !x.da { aus.push(self.stumm(b)); return aus } let mut z = vec![b.zeile("VPN", t("Sichere Verbindung mit einer WireGuard-Datei (.conf)"), b.knopf("Datei auswählen", Message::Tat(Tat::VpnDatei)))];
        for v in x.verbindungen.iter().filter(|v| matches!(v.art, Art::WireGuard | Art::Vpn)) { z.push(b.zeile_mit(Some(zeichen::VPN), v.name.as_str(), t(if self.dauert(&v.pfad) { "Einen Augenblick …" } else if v.an { "Verbunden" } else if v.auto { "Verbindet sich von selbst" } else { "Aus" }), b.knoepfe(vec![b.knopf("Bearbeiten", n(Nm::Bearbeiten(v.pfad.clone()))), b.gefahr("Entfernen", Message::Oeffnen(Dialog::VpnWeg { pfad: v.pfad.clone(), name: v.name.clone() })), b.schalter(v.an, Message::Tat(Tat::VpnAn(v.pfad.clone(), !v.an)))]), None)) }
        aus.push(b.karte(z));
        // Was die App eines Anbieters aufgebaut hat, stellt man auch dort ein
        if !x.fremdvpn.is_empty() { aus.push(b.gruppe(t("Von anderen Programmen"), x.fremdvpn.iter().map(|f| { let v = &f.vpn; let mut k = vec![]; if let Some((id, _)) = &f.app { k.push(b.knopf("Öffnen", Message::Tat(Tat::AppStarten(id.clone())))) } if v.trennbar() { k.push(b.knopf("Trennen", Message::Tat(Tat::FremdvpnAus(Box::new(v.clone()))))) }
            let mut unter = t(if self.dauert(v.schluessel()) || v.stand != kern::vpn::Stand::An { "Einen Augenblick …" } else { "Verbunden" }).to_string(); if let Some(a) = v.anbieter().filter(|a| !v.name.contains(a.name)) { unter = format!("{unter} · {}", a.name) } if !v.trennbar() { unter = format!("{unter} · {}", t(crate::dienste::netz::NUR_DORT)) }
            b.zeile_mit(Some(zeichen::VPN), v.name.as_str(), unter, b.knoepfe(k), None) }).collect())) }
        aus.push(b.hinweis(t("Die Datei bekommen Sie von Ihrer Firma, vom VPN-Anbieter oder vom Router zu Hause"))); aus
    }
    // ------------------------------------------------------------------ Proxy
    /// HTTPS geht über denselben Proxy wie HTTP
    fn proxy_gleich(&self, p: &Proxy) -> bool { self.netzi.gleich.unwrap_or(p.https == p.http || p.https.0.is_empty() && p.http.0.is_empty()) }
    pub(crate) fn proxy<'a>(&'a self, b: Bau, x: &'a Netz) -> Vec<El<'a>> {
        let p = self.netzi.proxy.as_ref().unwrap_or(&x.proxy); let f = b.f; let art = |a: Proxyart| n(Nm::Proxy(Box::new(Proxy { art: a, ..p.clone() })));
        let mut z = vec![b.zeile_breit("Proxy", t("Nur nötig, wenn Ihre Firma oder Schule einen vorschreibt"), b.segmente(vec![("Kein Proxy", art(Proxyart::Kein)), ("Automatisch", art(Proxyart::Pac)), ("Von Hand", art(Proxyart::Hand))], match p.art { Proxyart::Kein => Some(0), Proxyart::Pac => Some(1), Proxyart::Hand => Some(2), Proxyart::Anders => None }))];
        let feld = |i: u8, name: &'static str, bsp: &'static str, w: &'a str| -> El<'a> { let mut e = text_input(&beispiel(bsp), w).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); if b.an { e = e.on_input(move |s| n(Nm::Proxytext(i, s))).on_submit(n(Nm::Proxyfertig)) } column![b.matt(t(name), 13.0), e].spacing(5).width(Fill).into() };
        let paar = |i: u8, name: &'static str, port: &'static str, w: &'a (String, String)| -> El<'a> { row![feld(i, name, "proxy.firma.ch", &w.0), container(feld(i + 1, "Port", port, &w.1)).width(110)].spacing(12).into() }; let mut s = Column::new().spacing(14);
        match p.art {
            Proxyart::Pac => { s = s.push(feld(0, "Adresse der Proxy-Datei (PAC)", "http://proxy.firma.ch/proxy.pac", &p.pac)); z.push(container(s).padding([14, 20]).into()) }
            Proxyart::Hand => { let gleich = self.proxy_gleich(p); s = s.push(paar(1, if gleich { "Proxy für Webseiten" } else { "Proxy für HTTP" }, "8080", &p.http)); if !gleich { s = s.push(paar(3, "Proxy für HTTPS", "8080", &p.https)) } z.push(container(s).padding([14, 20]).into()); z.push(b.zeile_mit(None, t("Für HTTP und HTTPS denselben"), t("Das ist fast immer richtig"), b.schalter(gleich, n(Nm::Gleich)), None));
                z.push(container(column![paar(5, "SOCKS-Proxy, falls vorhanden", "1080", &p.socks), feld(7, "Ausnahmen: ohne Proxy erreichbar", "intranet.firma.ch, 192.168.0.0/16", &p.ausser)].spacing(14)).padding([14, 20]).into()) }
            _ => {}
        }
        let mut aus: Vec<El> = vec![b.karte(z)]; if let Some(e) = self.netzi.proxyfehler { aus.push(container(text(t(e)).size(stil::px(14.0)).color(f.gefahr)).padding([0, 4]).into()) }
        if self.netzi.proxy.as_ref().is_some_and(|p| *p != x.proxy) { aus.push(row![b.hinweis(t("Noch nicht angewendet")), space().width(Fill), b.haupt("Anwenden", Some(n(Nm::Proxyfertig)))].align_y(Center).into()) }
        aus.push(b.hinweis(t("Gilt für Firefox, Thunderbird und alle Programme, die sich an die Einstellungen des Desktops halten. Offene Programme übernehmen es zum Teil erst nach einem Neustart"))); aus
    }

    // ------------------------------------------------------------------ Dialog
    /// Inhalt der Auswahllisten: Jeder Eintrag trägt die ganzen Angaben, wie sie danach wären
    pub(crate) fn netzwahl(&self, l: Liste) -> Vec<(String, Message, bool)> {
        let Some(Dialog::Verbindung(d)) = &self.dialog else { return vec![] }; let a = &d.neu; let e = |s: &str, f: &dyn Fn(&mut Angaben)| { let mut m = a.clone(); f(&mut m); let an = m == *a; (s.to_string(), n(Nm::Angaben(Box::new(m))), an) };
        let zahlen = |v: &[(i32, &'static str)], jetzt: i32, f: &dyn Fn(&mut Angaben, i32)| { let mut z: Vec<_> = v.iter().map(|(w, s)| e(t(s), &|m| f(m, *w))).collect(); if !v.iter().any(|x| x.0 == jetzt) { z.push(e(t("Andere"), &|_| ())) } z };
        match l {
            Liste::Weg(v6) => { let jetzt = if v6 { a.v6.weg } else { a.v4.weg }; Weg::ALLE.into_iter().filter(|w| *w == jetzt || match a.art { Art::Kabel | Art::Wlan => true, Art::Mobil => matches!(w, Weg::Auto | Weg::NurAdresse | Weg::Aus), _ => matches!(w, Weg::Auto | Weg::Hand | Weg::Aus) }).map(|w| e(wegname(w, v6), &|m| if v6 { m.v6.weg = w } else { m.v4.weg = w })).collect() }
            Liste::Getaktet => zahlen(&[(0, "Automatisch"), (1, "Ja"), (2, "Nein")], a.getaktet, &|m, w| m.getaktet = w), Liste::Dot => zahlen(&[(-1, "Standard"), (0, "Aus"), (1, "Wenn möglich"), (2, "Immer")], a.dot, &|m, w| m.dot = w),
            Liste::Wecken => zahlen(&[(1, "Standard"), (0, "Aus"), (MAGISCH as i32, "Mit einem Weckpaket")], a.wecken as i32, &|m, w| m.wecken = w as u32), Liste::Sparen => zahlen(&[(0, "Standard"), (2, "Aus"), (3, "An")], a.sparen as i32, &|m, w| m.sparen = w as u32), Liste::Privat => zahlen(&[(-1, "Standard"), (0, "Aus"), (2, "An")], a.v6.privat, &|m, w| m.v6.privat = w),
            Liste::Tempo => { let mut v = vec![0, 10, 100, 1000, 2500, 5000, 10000]; if !v.contains(&a.tempo) { v.push(a.tempo); v.sort() } v.into_iter().map(|w| e(&if w == 0 { t("Automatisch").to_string() } else { tempo(w) }, &|m| m.tempo = w)).collect() }
            Liste::Geraet => { let mut v = vec![String::new()]; if let Some(x) = &self.d.netz { v.extend(match a.art { Art::Kabel => &x.kabel, Art::Wlan => &x.wlan, _ => &x.mobil }.iter().map(|g| g.name.clone())) }
            if !v.contains(&a.geraet) { v.push(a.geraet.clone()) } v.into_iter().map(|w| e(if w.is_empty() { t("An jeder") } else { &w }, &|m| m.geraet = w.clone())).collect() }
            Liste::Mac => [(Mac::Standard, "Standard"), (Mac::Echt, "Die eingebaute"), (Mac::Fest, "Je Netz eine eigene"), (Mac::Zufall, "Jedes Mal eine neue"), (Mac::Eigen, "Von Hand")].into_iter().map(|(w, s)| e(t(s), &|m| m.mac = w)).collect(), Liste::Band => [(Band::Beide, "Automatisch"), (Band::Lang, "2,4 GHz"), (Band::Kurz, "5 GHz")].into_iter().map(|(w, s)| e(t(s), &|m| m.band = w)).collect(),
            Liste::Schutz => [(Schutz::Offen, "Offen, ohne Passwort"), (Schutz::Wpa, "WPA2 oder WPA3 mit Passwort"), (Schutz::Wpa3, "Nur WPA3 mit Passwort"), (Schutz::Firma, "Firmennetz mit Benutzername"), (Schutz::Anderer, "Andere")].into_iter().filter(|x| x.0 != Schutz::Anderer || a.schutz == Schutz::Anderer).map(|(w, s)| e(t(s), &|m| m.schutz = w)).collect(),
            Liste::Eap => [Eap::Peap, Eap::Ttls, Eap::Tls, Eap::Pwd, Eap::Andere].into_iter().filter(|w| *w != Eap::Andere || a.firma.eap == Eap::Andere).map(|w| e(match w { Eap::Tls => t("TLS mit Zertifikat"), Eap::Andere => t("Andere"), w => w.name() }, &|m| { m.firma.eap = w; if !Innen::fuer(w).contains(&m.firma.innen) { m.firma.innen = Innen::default() } })).collect(),
            Liste::Innen => Innen::fuer(a.firma.eap).iter().map(|w| e(w.name(), &|m| m.firma.innen = *w)).collect(), Liste::Pruefung => [(Pruefung::System, "Mit den Zertifikaten des Systems"), (Pruefung::Datei, "Mit eigener Datei"), (Pruefung::Keine, "Nicht prüfen (unsicher)")].into_iter().map(|(w, s)| e(t(s), &|m| m.firma.pruefung = w)).collect(),
        }
    }
    pub(crate) fn netzdialog<'a>(&'a self, d: &'a Dialog, b: Bau) -> Option<(String, El<'a>, Vec<El<'a>>)> {
        let f = b.f; let zu = || b.knopf("Abbrechen", Message::DialogZu);
        Some(match d {
            Dialog::Verbindung(d) => self.verbindungsblatt(d, b),
            Dialog::VerbWeg { name, .. } => (tf("„{n}“ entfernen?", &[("{n}", name)]), b.matt(t("Ist danach keine mehr gespeichert, legt der PC beim nächsten Verbinden eine neue mit den üblichen Angaben an."), 14.5).into(), vec![zu(), b.gefahr("Entfernen", Message::DialogOk)]),
            Dialog::Hotspot { name, wort, band } => {
                let feld = |i: usize, titel: &'static str, w: &'a str| -> El<'a> { let e = text_input("", w).on_input(move |s| Message::Eingabe(i, Geheim(s))).on_submit(Message::DialogOk).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); column![b.matt(t(titel), 13.0), if i == 0 { e.id(EINGABE) } else { e }].spacing(5).into() };
                let nur_wlan = self.d.netz.as_ref().is_some_and(|x| x.wlan.len() == 1 && x.wlan[0].stand == Netzstand::Verbunden); let mut s = Column::new().spacing(14).push(feld(0, "Name, den andere sehen", name)).push(feld(1, "Passwort, mindestens 8 Zeichen", &wort.0)).push(column![b.matt(t("Band"), 13.0), b.segmente(vec![("Automatisch", n(Nm::Band(Band::Beide))), ("2,4 GHz", n(Nm::Band(Band::Lang))), ("5 GHz", n(Nm::Band(Band::Kurz)))], Some(match band { Band::Beide => 0, Band::Lang => 1, Band::Kurz => 2 }))].spacing(5));
                if nur_wlan { s = s.push(b.matt(t("Dieser PC trennt sich dafür von seinem WLAN. Das Internet für die anderen Geräte braucht dann ein Kabel oder Mobilfunk."), 13.0)) } (t("Hotspot einrichten").into(), s.into(), vec![zu(), b.haupt("Einschalten", hotspot_gut(name, &wort.0).then_some(Message::DialogOk))])
            }
            Dialog::WlanTeilen { name, wort, bild } => {
                let mut s = Column::new().spacing(14).align_x(Center).width(Fill); if let Some(h) = bild { s = s.push(container(image(h.clone()).width(220).height(220).filter_method(image::FilterMethod::Nearest).opacity(f.da)).style(move |_| stil::voll(iced::Color::WHITE, 10.0)).padding(4)) } s = s.push(b.matt(t("Mit der Kamera des Handys auf das Bild zielen, dann verbindet es sich"), 13.0));
                let mut k = vec![]; if wort.0.is_empty() { s = s.push(b.txt(t("Offen, ohne Passwort"), 15.0)) } else { s = s.push(column![b.matt(t("Passwort"), 13.0), b.txt(wort.0.as_str(), 17.0).font(stil::CODE)].spacing(4).align_x(Center)); k.push(b.knopf("Passwort kopieren", n(Nm::Kopieren(wort.0.to_string())))) } k.push(b.haupt("Schliessen", Some(Message::DialogZu))); (tf("„{n}“ teilen", &[("{n}", name)]), s.into(), k)
            }
            _ => return None,
        })
    }
    fn verbindungsblatt<'a>(&'a self, d: &'a Formular, b: Bau) -> (String, El<'a>, Vec<El<'a>>) {
        let b = Bau { schmal: self.breite < 700.0, eng: self.breite < 640.0, ..b }; let f = b.f; let a = &d.neu; let erstes = d.erstes();
        let feld = |z: Zeile, name: &'static str, bsp: &'static str, hilfe: &'static str| -> El<'a> { let geheim = matches!(z, Zeile::Wort | Zeile::Firmenwort | Zeile::Schluesselwort | Zeile::Mobilwort | Zeile::Pin) && !d.zeigen; let e = text_input(&beispiel(bsp), lesen(a, z)).on_input(move |s| n(Nm::Text(z, Geheim(s)))).on_submit(Message::DialogOk).secure(geheim).size(stil::px(15.0)).padding([10, 12]).style(stil::eingabe(f)); Column::new().spacing(5).width(Fill).push(b.matt(t(name), 13.0)).push(if z == erstes { e.id(EINGABE) } else { e }).push((!hilfe.is_empty()).then(|| b.matt(t(hilfe), 12.5))).into() };
        let wahl = |l: Liste, titel: &'static str, unter: &'static str| -> El<'a> { let jetzt = self.netzwahl(l).into_iter().find(|x| x.2).map(|x| x.0).unwrap_or_default(); let unter = if unter.is_empty() { "" } else { t(unter) }; b.zeile_mit(None, t(titel), unter, b.wahl(Feld::Netz(l), jetzt), None) };
        let schalter = |an: bool, titel: &'static str, unter: &'static str, um: &dyn Fn(&mut Angaben)| -> El<'a> { let mut m = a.clone(); um(&mut m); let unter = if unter.is_empty() { "" } else { t(unter) }; b.zeile_mit(None, t(titel), unter, b.schalter(an, n(Nm::Angaben(Box::new(m)))), None) };
        let datei = |x: Datei, titel: &'static str, p: &str| -> El<'a> { let name = std::path::Path::new(p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| t("Noch keine Datei").into()); b.zeile_mit(None, t(titel), name, b.knopf("Datei auswählen", Message::Tat(Tat::Netzdatei(x))), None) };
        // Bei einer gespeicherten Verbindung zeigt der Dialog das alte Passwort nicht, es gilt aber weiter
        let wort = |z: Zeile, neu: bool| -> El<'a> { feld(z, if neu { "Passwort" } else { "Neues Passwort" }, "", if neu { "" } else { "Leer lassen: Das bisherige gilt weiter" }) }; let zeigen = || -> El<'a> { b.zeile_mit(None, t("Passwort beim Tippen zeigen"), "", b.schalter(d.zeigen, n(Nm::Zeigen)), None) }; let ist_neu = d.pfad.is_none();
        let mut s = Column::new().spacing(14); let mut z: Vec<El<'a>> = vec![];
        match d.blatt {
            Blatt::Allgemein => {
                s = s.push(feld(Zeile::Name, "Name", "", "")); z.push(schalter(a.auto, "Automatisch verbinden", "Sobald es möglich ist, auch nach dem Neustart", &|m| m.auto = !m.auto));
                if a.auto && matches!(a.art, Art::Kabel | Art::Wlan) { let r = |w: i32| { let mut m = a.clone(); m.rang = w; n(Nm::Angaben(Box::new(m))) }; z.push(b.zeile_mit(None, t("Vorrang"), t("Bei mehreren möglichen gewinnt die grössere Zahl"), b.schrittwerk(a.rang.to_string(), (a.rang > -999).then(|| r(a.rang - 1)), (a.rang < 999).then(|| r(a.rang + 1))), None)) }
                z.push(schalter(a.alle, "Für alle Benutzer", "Sonst nur, solange Sie angemeldet sind", &|m| m.alle = !m.alle)); z.push(wahl(Liste::Getaktet, "Getaktete Verbindung", "Bei begrenztem Datenvolumen: Programme können dann sparen")); z.push(wahl(Liste::Dot, "Verschlüsseltes DNS", "Niemand unterwegs sieht, welche Seiten Sie aufrufen. „Immer“ geht nur mit passendem DNS-Server"));
            }
            Blatt::Zugang => match a.art {
                Art::Wlan => { let war = d.vor.schutz; s = s.push(feld(Zeile::Ssid, "Name des Netzes (SSID)", "", "")); z.push(wahl(Liste::Schutz, "Sicherheit", "")); z.push(schalter(a.versteckt, "Verstecktes Netz", "Es zeigt seinen Namen nicht selbst an", &|m| m.versteckt = !m.versteckt)); s = s.push(b.karte(std::mem::take(&mut z)));
                    match a.schutz { Schutz::Wpa | Schutz::Wpa3 => { s = s.push(wort(Zeile::Wort, ist_neu || war != a.schutz)); z.push(zeigen()) } Schutz::Firma => s = self.firma(d, s, &mut z, &feld, &wahl, &datei, &wort, &zeigen), _ => {} } }
                Art::Kabel => { let an = a.schutz == Schutz::Firma; z.push(schalter(an, "Anmeldung am Netz (802.1X)", "Verlangen manche Firmen und Schulen auch beim Kabel", &|m| m.schutz = if an { Schutz::Offen } else { Schutz::Firma })); s = s.push(b.karte(std::mem::take(&mut z))); if an { s = self.firma(d, s, &mut z, &feld, &wahl, &datei, &wort, &zeigen) } }
                Art::Mobil => { s = s.push(feld(Zeile::Apn, "Zugangspunkt (APN)", "", "Leer lassen: Der PC nimmt die Angaben des Anbieters")).push(feld(Zeile::Mobilkonto, "Benutzername", "", "Bei den meisten Anbietern leer")).push(feld(Zeile::Mobilwort, "Passwort", "", "")).push(feld(Zeile::Pin, "PIN der SIM-Karte", "", if ist_neu { "" } else { "Leer lassen: Die bisherige gilt weiter" })); z.push(zeigen()); z.push(schalter(!a.heim, "Roaming", "Im Ausland auch andere Netze benutzen, das kann kosten", &|m| m.heim = !m.heim)) }
                Art::WireGuard => if a.gegen.is_some() { s = s.push(feld(Zeile::Ziel, "Gegenstelle", "vpn.beispiel.ch:51820", "")).push(feld(Zeile::Netze, "Netze, die durch das VPN gehen", "0.0.0.0/0, ::/0", "0.0.0.0/0, ::/0 heisst: alles")).push(row![feld(Zeile::Wach, "Wach halten, alle … Sekunden", "25", ""), feld(Zeile::Port, "Eigener Port", "51820", "")].spacing(12)); z.push(b.zeile_mit(None, t("Schlüssel"), t("Bleiben, wie sie in der Datei standen"), space(), None)) } else { s = s.push(feld(Zeile::Port, "Eigener Port", "51820", "")); z.push(b.zeile_mit(None, t("Mehrere Gegenstellen"), t("Zum Ändern die Datei neu auswählen"), space(), None)) },
                Art::Vpn => {}
            },
            Blatt::V4 | Blatt::V6 => { let v6 = d.blatt == Blatt::V6; let i: &Ip = if v6 { &a.v6 } else { &a.v4 }; let setze = |m: &mut Angaben, f: &dyn Fn(&mut Ip)| f(if v6 { &mut m.v6 } else { &mut m.v4 }); z.push(wahl(Liste::Weg(v6), "Adresse", match i.weg { Weg::Auto => "Der Router vergibt alles", Weg::NurAdresse => "Adresse vom Router, DNS-Server von Ihnen", Weg::Hand => "Alle Angaben selbst eingeben", Weg::Lokal => "Nur für Geräte am selben Kabel, ohne Internet", Weg::Geteilt => "Angeschlossene Geräte kommen über diesen PC ins Internet", Weg::Aus => "Wird nicht benutzt" })); s = s.push(b.karte(std::mem::take(&mut z)));
                if matches!(i.weg, Weg::Hand | Weg::Geteilt) { s = s.push(feld(Zeile::Adressen(v6), "Adresse mit Netzmaske", if v6 { "2001:db8::20/64" } else { "192.168.1.20/24" }, if i.weg == Weg::Geteilt { "Leer lassen: Der PC wählt selbst" } else if v6 { "Mehrere mit Komma trennen" } else { "/24 ist dasselbe wie 255.255.255.0. Mehrere mit Komma trennen" })) }
                if i.weg == Weg::Hand { s = s.push(feld(Zeile::Gateway(v6), "Gateway (Router)", if v6 { "fe80::1" } else { "192.168.1.1" }, "")) } let frei = matches!(i.weg, Weg::Auto | Weg::NurAdresse | Weg::Hand);
                if frei { s = s.push(feld(Zeile::Dns(v6), if i.weg == Weg::Auto { "Zusätzliche DNS-Server" } else { "DNS-Server" }, if v6 { "2606:4700:4700::1111" } else { "1.1.1.1, 9.9.9.9" }, "")) }
                if i.weg != Weg::Aus && i.weg != Weg::Lokal { s = s.push(row![b.knopf_mit("Weitere Angaben", if d.mehr { zeichen::OBEN } else { zeichen::UNTEN }, n(Nm::Mehr))]) }
                if d.mehr && i.weg != Weg::Aus && i.weg != Weg::Lokal { if frei { s = s.push(feld(Zeile::Suche(v6), "Suchdomänen", "firma.ch, home.arpa", "Damit genügt „drucker“ statt „drucker.firma.ch“")).push(feld(Zeile::Routen(v6), "Eigene Routen", if v6 { "2001:db8:1::/48 fe80::1" } else { "10.0.0.0/8 192.168.1.1" }, "Ziel, Gateway und wenn nötig Metrik; mehrere mit Komma trennen")) }
                    if !v6 && matches!(i.weg, Weg::Auto | Weg::NurAdresse) { s = s.push(feld(Zeile::Kennung, "DHCP-Kennung", "", "Nur nötig, wenn der Anbieter eine verlangt")); z.push(schalter(i.rechnername, "Namen dieses PCs mitteilen", "Der Router zeigt ihn dann in seiner Liste", &|m| m.v4.rechnername = !m.v4.rechnername)) }
                    if matches!(i.weg, Weg::Auto | Weg::NurAdresse) { z.push(schalter(i.auto_routen, "Routen des Routers übernehmen", "", &|m| setze(m, &|i| i.auto_routen = !i.auto_routen))) }
                    if frei { z.push(schalter(i.nur_hier, "Nur für Ziele in diesem Netz", "Das Internet geht dann über eine andere Verbindung", &|m| setze(m, &|i| i.nur_hier = !i.nur_hier))) }
                    z.push(schalter(i.noetig, if v6 { "Ohne IPv6 nicht verbinden" } else { "Ohne IPv4 nicht verbinden" }, "", &|m| setze(m, &|i| i.noetig = !i.noetig))); if v6 { z.push(wahl(Liste::Privat, "Wechselnde Adressen", "Webseiten erkennen den PC so schlechter wieder")) } }
            }
            Blatt::Geraet => {
                z.push(wahl(Liste::Geraet, "Netzwerkkarte", "Die Verbindung gilt an jeder oder nur an dieser")); z.push(wahl(Liste::Mac, "Kennung (MAC)", "Woran das Netz diesen PC erkennt")); if a.mac == Mac::Eigen { z.push(container(feld(Zeile::Mac, "Eigene Kennung", "02:12:34:56:78:9A", "")).padding([12, 20]).into()) }
                if a.art == Art::Kabel { z.push(wahl(Liste::Tempo, "Tempo", "Nur ändern, wenn die Verbindung sonst nicht klappt")); z.push(wahl(Liste::Wecken, "Über das Netz aufwecken", "Wake-on-LAN, muss auch im BIOS eingeschaltet sein")) }
                else { z.push(wahl(Liste::Band, "Band", "5 GHz ist schneller, 2,4 GHz reicht weiter")); z.push(wahl(Liste::Sparen, "Strom sparen", "Aus hilft, wenn das WLAN träge ist oder abbricht")); s = s.push(feld(Zeile::Bssid, "Nur dieser Sender (BSSID)", "02:12:34:56:78:9A", "Leer lassen: Der PC nimmt den besten")) }
                s = s.push(feld(Zeile::Mtu, "Paketgrösse (MTU)", "1500", "Leer lassen: automatisch"));
            }
        }
        if !z.is_empty() { s = s.push(b.karte(z)) }
        let blaetter = d.blaetter(); let i = blaetter.iter().position(|x| x.0 == d.blatt); let kopf = container(b.segmente(blaetter.into_iter().map(|(x, s)| (s, n(Nm::Blatt(x)))).collect(), i)).center_x(Fill); let hoehe = (self.hoehe - 290.0).clamp(150.0, 420.0);
        let rollt = container(scrollable(container(s).padding(iced::Padding { top: 2.0, right: 16.0, bottom: 4.0, left: 2.0 })).style(stil::rollen(f)).width(Fill).height(Fill)).height(hoehe); let laeuft_schon = d.pfad.as_ref().is_some_and(|p| self.d.netz.as_ref().is_some_and(|x| x.verbindungen.iter().any(|v| v.an && v.pfad == *p)));
        let unten: Option<El> = match d.fehler { Some(e) => Some(text(t(e)).size(stil::px(14.0)).color(f.gefahr).font(mittel()).into()), None if laeuft_schon => Some(b.matt(t("Gilt sofort. Kommt damit keine Verbindung zustande, gelten wieder die alten Angaben."), 13.0).into()), None => None };
        let titel = if d.pfad.is_some() { tf("„{n}“ bearbeiten", &[("{n}", &d.vor.name)]) } else if a.art == Art::Wlan && !a.versteckt && !a.ssid.is_empty() { tf("Mit „{n}“ verbinden", &[("{n}", &a.ssid)]) } else { t(match a.art { Art::Wlan => "Mit verstecktem Netz verbinden", Art::Mobil => "Mobilfunk einrichten", _ => "Neue Kabelverbindung" }).into() };
        let los = if ist_neu && a.art == Art::Wlan { "Verbinden" } else if ist_neu { "Anlegen" } else { "Speichern" }; (titel, Column::new().spacing(16).push(kopf).push(rollt).push(unten).into(), vec![b.knopf("Abbrechen", Message::DialogZu), b.haupt(if d.laeuft { "Einen Augenblick …" } else { los }, (!d.laeuft).then_some(Message::DialogOk))])
    }
    #[allow(clippy::too_many_arguments, clippy::type_complexity)]
    fn firma<'a>(&'a self, d: &'a Formular, mut s: Column<'a, Message>, z: &mut Vec<El<'a>>, feld: &dyn Fn(Zeile, &'static str, &'static str, &'static str) -> El<'a>, wahl: &dyn Fn(Liste, &'static str, &'static str) -> El<'a>, datei: &dyn Fn(Datei, &'static str, &str) -> El<'a>, wort: &dyn Fn(Zeile, bool) -> El<'a>, zeigen: &dyn Fn() -> El<'a>) -> Column<'a, Message> {
        let x = &d.neu.firma; let neu = d.pfad.is_none() || d.vor.schutz != Schutz::Firma || (d.vor.firma.eap == Eap::Tls) != (x.eap == Eap::Tls); z.push(wahl(Liste::Eap, "Art der Anmeldung", "Steht in der Anleitung der Firma oder Schule, meistens PEAP")); if x.eap == Eap::Andere { return s }
        s = s.push(feld(Zeile::Konto, "Benutzername", "", "")); if x.eap == Eap::Tls { s = s.push(wort(Zeile::Schluesselwort, neu)); z.push(datei(Datei::Schluessel, "Privater Schlüssel", &x.schluessel)); z.push(datei(Datei::Zertifikat, "Eigenes Zertifikat", &x.zertifikat)) } else { s = s.push(wort(Zeile::Firmenwort, neu)) } z.push(zeigen()); if matches!(x.eap, Eap::Peap | Eap::Ttls) { z.push(wahl(Liste::Innen, "Prüfung des Passworts", "")) }
        if x.eap != Eap::Pwd { z.push(wahl(Liste::Pruefung, "Server prüfen", if x.pruefung == Pruefung::Keine { "Ein fremdes Netz könnte so an Ihr Passwort kommen" } else { "Damit sich kein fremdes Netz als dieses ausgibt" })); if x.pruefung == Pruefung::Datei { z.push(datei(Datei::Ca, "Zertifikat des Servers", &x.ca)) }
        if x.pruefung != Pruefung::Keine { s = s.push(feld(Zeile::Domaene, "Name des Servers", "radius.firma.ch", "Empfohlen: Nur dieser Server bekommt dann Ihr Passwort")) } }
        if matches!(x.eap, Eap::Peap | Eap::Ttls) { s = s.push(feld(Zeile::Anonym, "Name nach aussen", "anonymous@firma.ch", "Freiwillig: Statt des Benutzernamens sehen andere diesen")) } s
    }

    // ------------------------------------------------------------------ Ablauf
    pub(crate) fn netz_tut(&mut self, m: Nm) -> Task<Message> {
        let formular = |a: &mut Option<Dialog>, f: &mut dyn FnMut(&mut Formular)| if let Some(Dialog::Verbindung(d)) = a && !d.laeuft { f(d) };
        match m {
            Nm::Bearbeiten(p) => return self.tat(Tat::VerbLesen(p)), Nm::Neu(a) => return self.dialog(Dialog::Verbindung(Box::new(Formular::neu(*a)))), Nm::Blatt(b) => formular(&mut self.dialog, &mut |d| (d.blatt, d.fehler) = (b, None)), Nm::Mehr => formular(&mut self.dialog, &mut |d| d.mehr = !d.mehr), Nm::Zeigen => formular(&mut self.dialog, &mut |d| d.zeigen = !d.zeigen),
            Nm::Text(z, g) => formular(&mut self.dialog, &mut |d| { d.fehler = None; schreiben(&mut d.neu, z, g.0.chars().filter(|c| !c.is_control()).take(1000).collect()) }), Nm::Angaben(a) => formular(&mut self.dialog, &mut |d| { d.fehler = None; d.neu = (*a).clone() }),
            Nm::Alle => self.netzi.alle = !self.netzi.alle, Nm::Kopieren(s) => { self.sagen("Kopiert", true); return iced::clipboard::write(s) } Nm::Behalten => self.netzi.zurueck = None, Nm::Band(b) => if let Some(Dialog::Hotspot { band, .. }) = &mut self.dialog { *band = b },
            Nm::Proxy(p) => { self.netzi.proxyfehler = None; let aus = p.art == Proxyart::Kein; self.netzi.proxy = Some(*p); /* Ausschalten braucht keine Angaben, also gilt es sofort */ if aus { return self.netz_tut(Nm::Proxyfertig) } }
            Nm::Proxytext(i, s) => { let Some(x) = &self.d.netz else { return Task::none() }; let mut p = self.netzi.proxy.clone().unwrap_or_else(|| x.proxy.clone()); let gleich = self.proxy_gleich(&p); self.netzi.gleich.get_or_insert(gleich); *match i { 0 => &mut p.pac, 1 => &mut p.http.0, 2 => &mut p.http.1, 3 => &mut p.https.0, 4 => &mut p.https.1, 5 => &mut p.socks.0, 6 => &mut p.socks.1, _ => &mut p.ausser } = s; if gleich { p.https = p.http.clone() } (self.netzi.proxy, self.netzi.proxyfehler) = (Some(p), None) }
            Nm::Gleich => { let Some(x) = &self.d.netz else { return Task::none() }; let mut p = self.netzi.proxy.clone().unwrap_or_else(|| x.proxy.clone()); let neu = !self.proxy_gleich(&p); if neu { p.https = p.http.clone() } (self.netzi.gleich, self.netzi.proxy) = (Some(neu), Some(p)) }
            Nm::Proxyfertig => { let Some(p) = &self.netzi.proxy else { return Task::none() }; match proxy::pruefen(p) { Ok(p) => { (self.netzi.proxy, self.netzi.gleich, self.netzi.proxyfehler) = (None, None, None); return self.tat(Tat::Proxy(p)) } Err(e) => self.netzi.proxyfehler = Some(e) } }
        }
        Task::none()
    }
    /// „Speichern“ im Dialog einer Verbindung
    pub(crate) fn verbindung_ok(&mut self) -> Task<Message> {
        let Some(Dialog::Verbindung(d)) = &mut self.dialog else { return Task::none() }; if d.laeuft { return Task::none() }
        if d.pfad.is_some() && d.neu == d.vor { self.dialog = None; return Task::none() }
        if let Err((b, e)) = netz::pruefen(&d.neu, d.pfad.is_some().then_some(&d.vor)) { (d.blatt, d.fehler) = (b, Some(e)); if matches!(b, Blatt::V4 | Blatt::V6) && [&d.neu.v4.routen, &d.neu.v4.suche, &d.neu.v6.routen, &d.neu.v6.suche].iter().any(|s| !s.is_empty()) { d.mehr = true } return Task::none() }
        if self.warten.iter().any(|w| w == VERBINDUNG) { return Task::none() } let Some(Dialog::Verbindung(d)) = &mut self.dialog else { return Task::none() }; d.laeuft = true; let a = Netzauftrag { pfad: d.pfad.clone(), vor: d.vor.clone(), neu: d.neu.clone() }; self.tat(Tat::VerbSichern(Box::new(a)))
    }
    /// Ergebnis des Speicherns; `true`: Der Dialog zeigt den Fehler schon
    pub(crate) fn verbindung_getan(&mut self, fehler: Option<&'static str>) -> bool {
        let Some(Dialog::Verbindung(d)) = &mut self.dialog else { return false }; if !d.laeuft { return false } d.laeuft = false; match fehler { None => { self.dialog = None; false } Some(e) => { if e == crate::dienste::netz::ABGELEHNT { d.blatt = Blatt::Zugang } d.fehler = Some(e); true } }
    }
    /// Datei für die Anmeldung ist gewählt
    pub(crate) fn netzdatei(&mut self, x: Datei, p: String) { if let Some(Dialog::Verbindung(d)) = &mut self.dialog { d.fehler = None; *match x { Datei::Ca => &mut d.neu.firma.ca, Datei::Zertifikat => &mut d.neu.firma.zertifikat, Datei::Schluessel => &mut d.neu.firma.schluessel } = p } }
}
/// Merkmal für „eine Verbindung wird gerade gespeichert“
pub const VERBINDUNG: &str = "verbindung";
pub fn hotspot_gut(name: &str, wort: &str) -> bool { (1..=32).contains(&name.trim().len()) && (8..=63).contains(&wort.len()) && wort.bytes().all(|b| (32..127).contains(&b)) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn jedes_feld_schreibt_an_seine_stelle() {
        use Zeile::*; let mut a = Angaben { gegen: Some(Default::default()), ..Angaben::neu(Art::Kabel) }; let alle = [Name, Ssid, Wort, Konto, Anonym, Firmenwort, Domaene, Schluesselwort, Ziel, Netze, Wach, Port, Apn, Mobilkonto, Mobilwort, Pin, Mac, Bssid, Mtu, Kennung, Adressen(false), Adressen(true), Gateway(false), Gateway(true), Dns(false), Dns(true), Suche(false), Suche(true), Routen(false), Routen(true)];
        for (i, z) in alle.iter().enumerate() { schreiben(&mut a, *z, i.to_string()) } for (i, z) in alle.iter().enumerate() { assert_eq!(lesen(&a, *z), i.to_string(), "{z:?}") }
    }
    #[test] fn worte() { assert_eq!((tempo(1000).as_str(), tempo(2500).as_str(), tempo(866).as_str()), ("1 Gbit/s", "2,5 Gbit/s", "866 Mbit/s")); assert_eq!((menge(0).as_str(), menge(1_234_000_000).as_str(), menge(560_000_000).as_str()), ("0 kB", "1,2 GB", "560 MB")); assert!(hotspot_gut("PC", "12345678") && !hotspot_gut("", "12345678") && !hotspot_gut("PC", "1234567") && !hotspot_gut("PC", "zwölf-Zeichen")); assert!(strichbild("WIFI:T:WPA;S:x;P:y;;").is_some()); }
}
