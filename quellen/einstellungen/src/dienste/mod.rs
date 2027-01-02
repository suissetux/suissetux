// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Zugang zum System: lesen (`lesen` je Bereich) und ändern (`tun`). Nur über vorhandene Dienste, nichts läuft als root.
pub mod anzeige; pub mod apps; pub mod aussehen; pub mod benutzer; pub mod bild; pub mod bluetooth; pub mod ddc; pub mod drucker; pub mod energie; pub mod fenster; pub mod firewall; pub mod handy; pub mod hintergrund; pub mod netz; pub mod portal; pub mod proxy; pub mod schriften; pub mod schutz; pub mod sicherheit; pub mod staende; pub mod symbole; pub mod system; pub mod tastatur; pub mod ton; pub mod waechter; pub mod wireguard; pub mod zeiger; pub mod zeit;
use crate::daten::*;
use iced::futures::{Stream, StreamExt, channel::mpsc, stream};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tokio::sync::OnceCell;
pub use zbus::{Connection, zvariant::{OwnedValue, Value}};

pub type Fehler = Box<dyn std::error::Error + Send + Sync>;
pub type Werte = HashMap<String, OwnedValue>;
/// Fehler mit einem Text für den Benutzer (deutscher Schlüssel für `t`)
#[derive(Debug)] pub struct Hinweis(pub &'static str);
impl std::fmt::Display for Hinweis { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(self.0) } }
impl std::error::Error for Hinweis {}

static SITZUNG: OnceCell<Connection> = OnceCell::const_new();
static SYSTEM: OnceCell<Connection> = OnceCell::const_new();
pub async fn sitzung() -> Result<&'static Connection, Fehler> { Ok(SITZUNG.get_or_try_init(Connection::session).await?) }
pub async fn systembus() -> Result<&'static Connection, Fehler> { Ok(SYSTEM.get_or_try_init(Connection::system).await?) }

/// Meldungen, die ohne Zutun kommen (Bluetooth-Kopplung, Ton, zweiter Aufruf des Programms)
type Rohr = (Option<mpsc::UnboundedSender<Ereignis>>, Option<mpsc::UnboundedReceiver<Ereignis>>);
static ROHR: Mutex<Rohr> = Mutex::new((None, None));
fn rohr<R>(f: impl FnOnce(&mut Rohr) -> R) -> R { let mut r = ROHR.lock().unwrap_or_else(|e| e.into_inner()); if r.0.is_none() { let (a, b) = mpsc::unbounded(); *r = (Some(a), Some(b)) } f(&mut r) }
pub fn melden(e: Ereignis) { rohr(|r| { let _ = r.0.as_ref().map(|s| s.unbounded_send(e)); }) }
pub fn meldungen() -> impl Stream<Item = Ereignis> { match rohr(|r| r.1.take()) { Some(r) => r.boxed(), None => stream::pending().boxed() } }

pub fn wert<T: TryFrom<OwnedValue>>(w: &Werte, k: &str) -> Option<T> { w.get(k).and_then(|v| v.try_clone().ok()).and_then(|v| T::try_from(v).ok()) }
pub async fn alle_werte(c: &Connection, ziel: &str, pfad: &str, schnittstelle: &str) -> Result<Werte, Fehler> {
    Ok(tokio::time::timeout(Duration::from_secs(5), c.call_method(Some(ziel), pfad, Some("org.freedesktop.DBus.Properties"), "GetAll", &(schnittstelle,))).await??.body().deserialize()?)
}
pub async fn setzen(c: &Connection, ziel: &str, pfad: &str, schnittstelle: &str, name: &str, w: Value<'_>) -> Result<(), Fehler> { bitten(c, ziel, pfad, "org.freedesktop.DBus.Properties", "Set", &(schnittstelle, name, w)).await }
/// Aufruf, bei dem der Dienst nach dem Passwort fragen darf (polkit)
pub async fn bitten<B: serde::Serialize + zbus::zvariant::DynamicType>(c: &Connection, ziel: &str, pfad: &str, schnittstelle: &str, was: &str, b: &B) -> Result<(), Fehler> {
    let p = zbus::Proxy::new(c, ziel.to_owned(), pfad.to_owned(), schnittstelle.to_owned()).await?;
    // Leere und gefüllte Antworten sind recht: nur der Erfolg zählt
    match p.call_with_flags::<_, _, ()>(was.to_owned(), zbus::proxy::MethodFlags::AllowInteractiveAuth.into(), b).await { Ok(_) | Err(zbus::Error::Variant(_)) => Ok(()), Err(e) => Err(e.into()) }
}
pub async fn gibt_es(c: &Connection, name: &str) -> bool { c.call_method(Some("org.freedesktop.DBus"), "/org/freedesktop/DBus", Some("org.freedesktop.DBus"), "NameHasOwner", &(name,)).await.ok().and_then(|m| m.body().deserialize().ok()).unwrap_or(false) }
/// Der Benutzer hat die Passwortfrage abgebrochen: kein Fehler, nur nichts geändert
pub fn abgebrochen(f: &Fehler) -> bool {
    let t = f.to_string(); ["AccessDenied", "NotAuthorized", "PermissionDenied", "Cancelled", "InteractiveAuthorizationRequired", "abgebrochen"].iter().any(|w| t.contains(w))
}
pub async fn laufen(befehl: &[&str]) -> Result<String, Fehler> {
    let a = tokio::time::timeout(Duration::from_secs(20), tokio::process::Command::new(befehl[0]).args(&befehl[1..]).stdin(std::process::Stdio::null()).kill_on_drop(true).output()).await??;
    if !a.status.success() { return Err(format!("{}: {}", befehl[0], String::from_utf8_lossy(&a.stderr).trim()).into()) }
    Ok(String::from_utf8_lossy(&a.stdout).into_owned())
}
pub fn im_pfad(p: &str) -> bool { std::env::var_os("PATH").is_some_and(|v| std::env::split_paths(&v).any(|o| o.join(p).is_file())) }

/// Einen Wert in einer KDE-Datei unter `~/.config` ändern und laufenden Programmen melden
pub async fn kde(datei: &str, werte: &[(&str, &str, &str)]) -> Result<(), Fehler> {
    let p = kern::konfig_ordner().join(datei); let alt = kern::lesen_oder_leer(&p)?; let mut t = alt.clone();
    for (g, k, w) in werte { t = kern::ini::setzen(&t, g, k, w) }
    if t != alt { kern::sicher_schreiben(&p, &t)? }
    let mut m: HashMap<String, Vec<Vec<u8>>> = HashMap::new(); for (g, k, _) in werte { m.entry(g.replace("][", "\u{1d}")).or_default().push(k.as_bytes().to_vec()) }
    sitzung().await?.emit_signal(None::<&str>, format!("/{datei}"), "org.kde.kconfig.notify", "ConfigChanged", &(m,)).await?; Ok(())
}
/// Eigener Wert, sonst Vorgabe des Systems
pub fn kde_lesen(datei: &str, gruppe: &str, k: &str) -> Option<String> {
    [kern::konfig_ordner(), "/etc/xdg".into()].iter().find_map(|o| std::fs::read_to_string(o.join(datei)).ok().and_then(|t| kern::ini::lesen(&t, gruppe, k).map(str::to_string)))
}
pub async fn kwin_neu() -> Result<(), Fehler> { sitzung().await?.call_method(Some("org.kde.KWin"), "/KWin", Some("org.kde.KWin"), "reconfigure", &()).await?; Ok(()) }

pub async fn lesen(s: Seite) -> Result<Teil, Fehler> {
    Ok(match s {
        Seite::Bildschirm => Teil::Anzeige(anzeige::lesen().await?), Seite::Ton => Teil::Ton(ton::lesen()), Seite::Aussehen | Seite::Schriften => Teil::Aussehen(aussehen::lesen().await), Seite::Internet | Seite::Kabel | Seite::Wlan | Seite::Vpn | Seite::Proxy => Teil::Netz(netz::lesen().await?),
        Seite::Geraete => Teil::Geraete(system::geraete().await), Seite::Bluetooth => Teil::Bluetooth(bluetooth::lesen().await?), Seite::Maus => Teil::Zeiger(zeiger::lesen().await?), Seite::Tastatur => Teil::Tastatur(tastatur::lesen().await), Seite::Drucker => Teil::Drucker(drucker::lesen().await), Seite::Firewall => Teil::Firewall(firewall::lesen().await?),
        Seite::Zeit => Teil::Zeit(zeit::lesen().await?), Seite::Apps => Teil::Apps(apps::lesen().await), Seite::Sicherheit => Teil::Sicherheit(sicherheit::lesen().await), Seite::Energie => Teil::Energie(energie::lesen().await?), Seite::System => Teil::System(system::lesen().await?), Seite::Info => Teil::Info(system::info().await), Seite::Benutzer => Teil::Benutzer(benutzer::lesen().await), Seite::Handy => Teil::Handy(handy::lesen().await?), Seite::Wiederherstellung => Teil::Staende(staende::lesen()),
    })
}
/// Signale, nach denen eine Seite neu liest. `true` = Systembus
fn regeln(s: Seite) -> &'static [(bool, &'static str)] {
    match s {
        Seite::Bildschirm => &[(false, "type='signal',interface='org.kde.ScreenBrightness.Display'"), (false, "type='signal',interface='org.kde.ScreenBrightness'"), (false, "type='signal',path='/kwinrc',interface='org.kde.kconfig.notify'")],
        // Bluetooth gehört zum Flugmodus, kioslaverc ist der Proxy
        Seite::Internet | Seite::Kabel | Seite::Wlan | Seite::Vpn | Seite::Proxy => &[(true, "type='signal',sender='org.freedesktop.NetworkManager'"), (true, "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.freedesktop.NetworkManager'"), (true, "type='signal',sender='org.bluez',member='PropertiesChanged',arg0='org.bluez.Adapter1'"), (false, "type='signal',path='/kioslaverc',interface='org.kde.kconfig.notify'")],
        Seite::Bluetooth | Seite::Geraete => &[(true, "type='signal',sender='org.bluez'"), (true, "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.bluez'")],
        Seite::Handy => &[(false, "type='signal',sender='org.kde.kdeconnect'"), (false, "type='signal',sender='org.freedesktop.DBus',member='NameOwnerChanged',arg0='org.kde.kdeconnect'")],
        Seite::Maus => &[(false, "type='signal',sender='org.kde.KWin',interface='org.kde.KWin.InputDeviceManager'")],
        Seite::Zeit => &[(true, "type='signal',sender='org.freedesktop.timedate1'"), (true, "type='signal',sender='org.freedesktop.locale1'")],
        Seite::Energie => &[(true, "type='signal',sender='org.freedesktop.UPower.PowerProfiles'"), (true, "type='signal',sender='org.freedesktop.UPower',path='/org/freedesktop/UPower/devices/DisplayDevice'"), (false, "type='signal',sender='org.kde.Solid.PowerManagement',path='/org/kde/Solid/PowerManagement/PolicyAgent'"), (false, "type='signal',path='/powerdevilrc',interface='org.kde.kconfig.notify'")],
        Seite::System => &[(true, "type='signal',sender='org.freedesktop.hostname1'")],
        _ => &[],
    }
}
/// Liest die Seite sofort und nach jedem passenden Signal neu; mehrere kurz hintereinander zählen als eines
pub fn beobachten(s: &Seite) -> iced::futures::stream::BoxStream<'static, Ereignis> {
    let s = *s; let (tx, rx) = mpsc::unbounded();
    let fuehrer = async move {
        let (stoss, mut an) = tokio::sync::mpsc::channel::<()>(1); let mut faeden = tokio::task::JoinSet::new();
        for (system, r) in regeln(s) {
            let c = if *system { systembus().await } else { sitzung().await }; let Ok(c) = c else { continue };
            match zbus::MessageStream::for_match_rule(*r, c, Some(64)).await { Ok(mut m) => { let stoss = stoss.clone(); faeden.spawn(async move { while m.next().await.is_some() { let _ = stoss.try_send(()); } }); } Err(e) => eprintln!("{r}: {e}") }
        }
        // „Aktualisieren“ beginnt hier von vorn und soll auch den Schutz neu ansehen
        if s == Seite::Sicherheit { schutz::vergessen(); faeden.spawn(schutz::beobachten(stoss.clone())); }
        // Der Zustand des Systems soll von jetzt sein, nicht von heute früh
        if s == Seite::Wiederherstellung { let stoss = stoss.clone(); faeden.spawn(async move { if staende::ansehen().await { let _ = stoss.try_send(()); } }); }
        // KWin schreibt jede Änderung an den Bildschirmen in seine Datei; ob einer eingesteckt wurde, weiss der Kern
        let mut dateien = if s == Seite::Bildschirm { waechter::dateien(vec![kern::konfig_ordner().join("kwinoutputconfig.json")]) } else { None };
        // Netz und Geräte ändern sich auch ohne Signal (Signalstärke)
        let takt = match s { Seite::Bildschirm => 60, Seite::Kabel | Seite::Wlan => 3, Seite::Internet | Seite::Vpn | Seite::Bluetooth | Seite::Handy => 10, Seite::Energie => 30, Seite::System => 300, Seite::Sicherheit | Seite::Geraete => 8, Seite::Drucker => 4, Seite::Wiederherstellung => 5, _ => 3600 };
        let mut gefragt: HashMap<String, Option<bool>> = HashMap::new(); let mut druck = druckstand::wache().aenderungen();
        loop {
            druck.borrow_and_update();
            match lesen(s).await { Ok(t) => { if let Teil::Anzeige(a) = &t { for x in a.schirme.iter().filter(|x| x.an && x.ddc) {
                // Je Besuch der Seite und nach jedem HDR-Wechsel einmal: Man kann den Wert auch am Monitor selbst verstellen
                if gefragt.insert(x.anschluss.clone(), x.hdr) != Some(x.hdr) { let (n, stoss) = (x.anschluss.clone(), stoss.clone()); faeden.spawn(async move { if ddc::lesen(&n).await { let _ = stoss.try_send(()); } }); }
            } } if tx.unbounded_send(Ereignis::Teil(t)).is_err() { return } } Err(e) => eprintln!("{s:?}: {e}") }
            let stecker = async { if s != Seite::Bildschirm { return std::future::pending().await } let alt = stecker(); loop { if waechter::warten(&mut dateien, 3).await || stecker() != alt { return } } };
            let drucker = async { if !matches!(s, Seite::Drucker | Seite::Geraete) || druck.changed().await.is_err() { std::future::pending().await } };
            tokio::select! { _ = drucker => {} _ = stecker => tokio::time::sleep(Duration::from_millis(150)).await, _ = an.recv() => { tokio::time::sleep(Duration::from_millis(120)).await; while an.try_recv().is_ok() {} } _ = tokio::time::sleep(Duration::from_secs(takt)) => {} }
        }
    };
    stream::select(rx, stream::once(fuehrer).filter_map(|_| async { None })).boxed()
}

/// Welche Anschlüsse belegt sind; der Kern merkt es sich, das Lesen weckt keinen Bildschirm
fn stecker() -> Vec<(std::path::PathBuf, String)> { let mut v: Vec<_> = std::fs::read_dir("/sys/class/drm").into_iter().flatten().flatten().filter_map(|e| { let p = e.path().join("status"); std::fs::read_to_string(&p).ok().map(|s| (p, s)) }).collect(); v.sort(); v }

/// Hell/Dunkel, Hintergrund, Animationen und Nachtlicht stehen in `desktop.toml`; andere Programme ändern sie auch
pub fn desktopdatei() -> iced::futures::stream::BoxStream<'static, Ereignis> {
    let (tx, rx) = mpsc::unbounded();
    let waechter = async move {
        if let Err(e) = aussehen::uebernehmen().await { eprintln!("Textgrösse: {e}") }
        let mut dateien = waechter::dateien(vec![kern::einstellungen::Einstellungen::datei(), crate::umstellen::STAND.into()]);
        let stand = || std::fs::metadata(kern::einstellungen::Einstellungen::datei()).ok().and_then(|m| Some((m.modified().ok()?, m.len()))); let mut alt = None; let mut nacht = None; let mut lauf = None;
        loop {
            let neu = stand(); if neu != alt || nacht.is_none() { alt = neu; let n = kern::einstellungen::Einstellungen::laden().nachtlicht; if tx.unbounded_send(Ereignis::Teil(Teil::Aussehen(aussehen::lesen().await))).is_err() { return } if nacht.is_some_and(|x| x != n) { let _ = tx.unbounded_send(Ereignis::Nacht); } nacht = Some(n) }
            let l = crate::umstellen::stand(); if l != lauf { lauf = l; let _ = tx.unbounded_send(Ereignis::Sprache(lauf.clone())); }
            waechter::warten(&mut dateien, 600).await; tokio::time::sleep(Duration::from_millis(30)).await;
        }
    };
    stream::select(rx, stream::once(waechter).filter_map(|_| async { None })).boxed()
}

pub async fn tun(t: Tat) -> Result<Folge, Fehler> {
    use Tat::*;
    match t {
        Anzeige { neu, alt } => anzeige::proben(&neu, &alt).await?, Anordnung(v) => { anzeige::rueckweg_vergessen(); anzeige::anwenden(&anzeige::befehle(&v)).await? } Vrr(n, v) => { anzeige::rueckweg_vergessen(); anzeige::vrr(&n, v).await? } Helligkeit(n, v) => anzeige::helligkeit(&n, v).await?,
        Nits(n, v) => anzeige::nits(&n, v).await?, Farbkraft(n, v) => anzeige::farbkraft(&n, v).await?, Kalibrieren(n) => anzeige::kalibrieren(&n).await?, Spiele { hell, spitze, nits } => anzeige::spiele(hell, spitze, nits).await?, Farbe { anschluss, neu, alt, hdr } => anzeige::farbe(&anschluss, neu, alt, hdr).await?,
        HdrAbWerk { anschluss, nits, alt } => anzeige::hdr_ab_werk(&anschluss, nits, alt).await?, Schaerfe(n, v) => anzeige::schaerfe(&n, v).await?, Monitor { anschluss, neu, alt } => anzeige::monitor(&anschluss, neu, alt).await?, MonitorSchaerfe(n, w) => ddc::setzen(&n, ddc::SCHAERFE, w).await?, Profil { anschluss, neu, alt, hdr } => anzeige::profil(&anschluss, &neu, &alt, hdr).await?,
        Nachtlicht(an) => aussehen::nachtlicht(an).await?, Waerme(k) => anzeige::waerme(k).await?, WaermeProbe(k) => anzeige::waerme_probe(k).await?,
        Laut(v) => ton::tun(ton::Wunsch::Laut(v)), Stumm(v) => ton::tun(ton::Wunsch::Stumm(v)), Ausgabe(n) => ton::tun(ton::Wunsch::Ausgabe(n)), MikroLaut(v) => ton::tun(ton::Wunsch::MikroLaut(v)), MikroStumm(v) => ton::tun(ton::Wunsch::MikroStumm(v)), Eingabe(n) => ton::tun(ton::Wunsch::Eingabe(n)),
        Balance(v) => ton::tun(ton::Wunsch::Balance(v)), Betriebsart(k, p) => ton::tun(ton::Wunsch::Betriebsart(k, p)), AppLaut(n, v) => ton::tun(ton::Wunsch::AppLaut(n, v)), AppStumm(n, an) => ton::tun(ton::Wunsch::AppStumm(n, an)),
        Testton { ziel, kanaele, nur } => ton::testton(&ziel, &kanaele, nur).await?, Mikroprobe(q) => ton::mikroprobe(&q).await?,
        Dunkel(an) => aussehen::dunkel(an).await?, Design(id) => aussehen::design(id).await?, DesignBild(an) => aussehen::design_bild(an)?, Symbolsatz(s) => aussehen::symbolsatz(s).await?, Ordnerfarbe(f) => aussehen::ordnerfarbe(f).await?,
        Bild { hell, dunkel } => aussehen::hintergrund(&hell, &dunkel)?, BildWaehlen(ziel) => if let Some(p) = portal::datei("Bild auswählen", "Bilder", &["*.png", "*.jpg", "*.jpeg", "*.webp", "*.PNG", "*.JPG", "*.JPEG"], "PICTURES").await? { aussehen::bild(&p, ziel).await? },
        Textgroesse(p) => aussehen::textgroesse(p).await?, Symbole(o, g) => aussehen::symbole(o, g).await?,
        SchriftArt(o, art) => aussehen::schriftart(o, &art).await?, SchriftGroesse(o, p) => aussehen::schriftgroesse(o, p).await?, SchriftenAbWerk => aussehen::schriften_ab_werk().await?, Tempo(t) => aussehen::tempo(t).await?, Klaenge(k) => aussehen::klaenge(&k)?, Klangprobe(k, aus) => aussehen::klangprobe(k, &aus).await?, Erinnern(an) => aussehen::erinnern(an)?, TonerErinnern(an) => aussehen::toner_erinnern(an)?, DruckerAnbieten(an) => aussehen::drucker_anbieten(an)?,
        Mauszeiger(n) => aussehen::zeiger("cursorTheme", "gtk-cursor-theme-name", aussehen::ZEIGER[(n as usize).min(4)].into()).await?, Zeigergroesse(n) => aussehen::zeiger("cursorSize", "gtk-cursor-theme-size", aussehen::ZEIGERGROESSEN[(n as usize).min(2)].to_string()).await?,
        WlanAn(an) => netz::wlan_an(an).await?, WlanSuchen => netz::suchen().await?, WlanVerbinden(n, w) => netz::verbinden(&n, w.map(|g| g.0)).await?, WlanTrennen => netz::trennen().await?, WlanVergessen(n) => netz::vergessen(&n).await?,
        VpnDatei => if let Some(p) = portal::datei("VPN-Datei auswählen", "WireGuard", &["*.conf"], "DOWNLOAD").await? { netz::vpn_neu(&p).await? }, VpnAn(p, an) => netz::vpn_an(&p, an).await?, FremdvpnAus(v) => netz::fremdvpn_aus(&v).await?, AppStarten(id) => apps::starten(&id).await?, VpnWeg(p) | VerbWeg(p) => netz::weg(&p).await?,
        NetzAn(an) => netz::netz_an(an).await?, Flugmodus(an) => netz::flug(an).await?, MobilAn(an) => netz::mobil_an(an).await?, GeraetAn(p, an) => netz::geraet_an(&p, an).await?, VerbAn(p) => netz::verb_an(&p).await?, VerbLesen(p) => { let a = netz::angaben(&p).await?; return Ok(Folge::Verbindung(p, Box::new(a))) }
        VerbSichern(a) => return Ok(Folge::VerbFertig(netz::sichern(&a).await?)), NetzZurueck => { netz::zurueck().await?; return Ok(Folge::NetzZurueck) } WlanWort { pfad, name } => { let (wort, versteckt) = netz::wort(&pfad).await?; return Ok(Folge::WlanWort { name, wort, versteckt }) }
        HotspotAn(an) => netz::hotspot_an(an).await?, HotspotLesen => { let (name, wort, band) = netz::hotspot_lesen().await?; return Ok(Folge::Hotspot { name, wort, band }) } Hotspot { name, wort, band } => netz::hotspot_sichern(&name, &wort.0, band).await?, Proxy(p) => proxy::setzen(&p).await?,
        Netzdatei(d) => if let Some(p) = netz::datei(d).await? { return Ok(Folge::Netzdatei(d, p)) }, Anmeldeseite => netz::anmeldeseite().await?,
        BtAn(an) => bluetooth::an(an).await?, BtSuchen(an) => bluetooth::suchen(an).await?, BtKoppeln(p) => bluetooth::koppeln(&p).await?, BtVerbinden(p, an) => bluetooth::verbinden(&p, an).await?, BtWeg(p) => bluetooth::weg(&p).await?, BtAntwort(ja) => bluetooth::antwort(ja), HandySuchen => handy::suchen().await?, Handy(id, was) => return handy::tun(&id, was).await,
        Zeiger { pad, was, wert } => zeiger::setzen(pad, was, wert).await?, Belegungen(v) => tastatur::belegen(&v).await?, Tastentempo(n) => tastatur::tempo(n).await?, Numlock(an) => tastatur::numlock(an).await?,
        Leistenhoehe(n) => aussehen::leistenhoehe(n)?, Schweben(an) => aussehen::schweben(an)?, Leistenlage(l) => aussehen::leistenlage(l)?, Menuelage(l) => aussehen::menuelage(l)?, Titelleiste(an) => aussehen::titelleiste(an).await?, Uebersicht(an) => aussehen::uebersicht(an)?, Titelhoehe(n) => aussehen::titelhoehe(n).await?, Glas(an) => aussehen::glas(an).await?,
        Benutzer(a, b) => return Ok(Folge::Benutzer(benutzer::tun(&a, b.as_ref()).await?)), EigenesBild(b) => { benutzer::eigenes_bild(b.as_ref()).await?; return Ok(Folge::EigenesBild) }
        DruckerSuchen => return Ok(Folge::Druckfunde(drucker::suchen().await?)), DruckerTreiber => return Ok(Folge::Treiber(drucker::treiber().await?)), DruckerNeu(f, m) => return drucker::einrichten(f, m).await, DruckerAdresse(a, m) => return Ok(Folge::DruckerDa(drucker::von_hand(&a, m.as_deref()).await?, a)),
        DruckerStandard(k) => drucker::standard(&k).await?, DruckerOption { kennung, schluessel, wert } => drucker::option(&kennung, &schluessel, &wert).await?, DruckerName { kennung, name, ort } => drucker::umbenennen(&kennung, &name, &ort).await?,
        DruckerAnhalten(k, an) => drucker::anhalten(&k, an).await?, DruckerWeg(k) => drucker::weg(&k).await?, Testseite(k) => { drucker::testseite(&k).await?; return Ok(Folge::Testseite) } AuftragWeg(n) => drucker::abbrechen(n).await?, Firewall(a) => firewall::aendern(&a).await?, Stand(s) => staende::tun(&s).await?, Timeshift => system::starten("timeshift-gtk", &["timeshift-launcher"]).await?,
        ZeitAuto(an) => zeit::auto(an).await?, ZeitStellen(us) => zeit::stellen(us).await?, Zone(z) => zeit::zone(&z).await?, Sprache(l) => { crate::umstellen::wechseln(&l).await?; return Ok(Folge::SpracheNeu) } Region(l) => crate::umstellen::ort("--region", &l).await?, Metrisch(an) => crate::umstellen::ort("--masse", if an { "metrisch" } else { "zoll" }).await?, Abmelden => system::abmelden().await?,
        Standard(i, id) => apps::standard(i, &id).await?, StartAn(d, an) => apps::start_an(&d, an)?, StartNeu(id) => apps::start_neu(&id)?, StartWeg(d) => apps::start_weg(&d)?,
        Sperre(m) => sicherheit::sperre(m).await?, Passwort(a, n) => { sicherheit::passwort(&a.0, &n.0).await?; return Ok(Folge::PasswortNeu(sicherheit::brieftasche())) } FingerEin(n) => { sicherheit::finger_ein(n).await?; return Ok(Folge::FingerFertig) } FingerWeg(n) => sicherheit::finger_weg(n).await?, SchluesselFrei(p) => { sicherheit::schluessel_frei(&p.0).await?; return Ok(Folge::SchluesselFrei) } Werbeschutz(an) => sicherheit::werbeschutz(an).await?, Brieftasche => sicherheit::brieftasche_aendern().await?,
        Dunkler { akku, min } => energie::dunkler(akku, min).await?, Aus { akku, min } => energie::aus(akku, min).await?, Standby { akku, min } => energie::standby(akku, min).await?, Leistung(p) => energie::leistung(&p).await?, Einschalttaste(w) => energie::taste(w).await?, Deckel { akku, was } => energie::deckel(akku, was).await?, DeckelWach(an) => energie::deckel_wach(an).await?,
        AkkuNiedrig(p) => energie::niedrig(p).await?, AkkuKritisch(w) => energie::kritisch(w).await?, AkkuSchonen(an) => energie::schonen(an).await?, Blockieren(an) => energie::blockieren(an).await?, Systeminfo(s) => system::starten("suisysteminfo", &["suisysteminfo", s]).await?, Name(n) => system::name(&n).await?, Updates => system::starten("suisoftware", &["suisoftware", "--updates"]).await?, Ueber => herkunft::zeigen("suissetux"),
    }
    Ok(Folge::Nichts)
}
#[cfg(test)]
mod tests { #[test] fn abbruch() { assert!(super::abgebrochen(&"org.freedesktop.DBus.Error.AccessDenied: x".into())); assert!(!super::abgebrochen(&"kaputt".into())) } }
