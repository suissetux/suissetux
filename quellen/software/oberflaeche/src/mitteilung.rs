// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Mitteilung auf dem Desktop, wenn ein Auftrag fertig ist: Symbol und Name der App, darunter was geschah.
//! Der Hinweis `x-suissetux-app` nennt die Seite, die ein Klick in Sui-Software öffnet. Das übernimmt der Desktop, darum geht es auch, wenn das Fenster längst zu ist.
use crate::{ansicht::fehler_text, app::{Auftrag, Tun}};
use kern::{auftrag::{Art, Grund}, datei::Dateiart, sprache::t, text::kuerzen};
use std::{collections::HashMap, time::Duration};
use zbus::zvariant::Variant;
const N: &str = "org.freedesktop.Notifications";

/// Breite, Höhe und RGBA-Punkte
pub type Bild = (u32, u32, Vec<u8>);
#[derive(Clone, Debug, PartialEq)]
pub struct Mitteilung { pub titel: String, pub text: String, pub bild: Option<Bild>, /// App oder „updates“
    pub ziel: String, pub gut: bool, /// Wirkt erst nach einem Neustart: Der Desktop bietet ihn gleich an
    pub neustart: bool }
impl Mitteilung {
    /// `ganz`: Der Satz fasst alles zusammen; sonst sagt die Meldung schon selbst, dass der Neustart fehlt
    pub fn neustart_dazu(&mut self, ganz: bool) { self.neustart = true; if ganz { self.text = t("Updates sind installiert. Starten Sie den Computer neu, damit sie wirken.").into() } }
}
/// Das System ist aktualisiert
pub fn installiert() -> Mitteilung { Mitteilung { titel: t("Updates").into(), text: t("Updates sind installiert").into(), bild: None, ziel: "updates".into(), gut: true, neustart: false } }

/// `grund`: `None` bei Erfolg
pub fn aus(a: &Auftrag, grund: Option<Grund>) -> Mitteilung {
    let system = a.app.is_none() && (a.titel.is_empty() || a.art() == Art::Reparieren); let quelle = matches!(&a.tun, Tun::Datei { datei, .. } if datei.art == Dateiart::Quelle);
    let text = match (grund, a.art()) {
        (None, _) if quelle => t("Die Quelle ist hinzugefügt").into(),
        (None, _) if matches!(&a.tun, Tun::Firmware(u) if u.neustart) => t("Die Firmware liegt bereit und wird beim nächsten Neustart eingespielt").into(),
        (None, Art::Entfernen) => t("Wurde deinstalliert").into(),
        (None, Art::Aktualisieren | Art::Reparieren) => t(if system { "Updates sind installiert" } else { "Ist auf dem neusten Stand" }).into(),
        (None, _) => t("Ist installiert und bereit").into(),
        (Some(Grund::Abgebrochen), Art::Entfernen) => t("Deinstallation abgebrochen").into(),
        (Some(Grund::Abgebrochen), Art::Aktualisieren | Art::Reparieren) => t("Update abgebrochen").into(),
        (Some(Grund::Abgebrochen), _) => t("Installation abgebrochen").into(),
        (Some(g), art) => {
            let (titel, satz) = fehler_text(g);
            format!("{}: {}. {satz}", t(match art { Art::Entfernen => "Nicht deinstalliert", Art::Aktualisieren | Art::Reparieren => "Nicht aktualisiert", _ => "Nicht installiert" }), t(titel))
        }
    };
    let ziel = a.app.clone().or_else(|| match &a.tun { Tun::Datei { datei, .. } if !quelle => Some(datei.kennung.clone()), _ => None }).unwrap_or_else(|| "updates".into());
    Mitteilung { titel: if system { t("Updates").into() } else { kuerzen(&a.titel, 60).to_string() }, text, bild: None, ziel, gut: grund.is_none(), neustart: false }
}
async fn rufen(m: Mitteilung) -> zbus::Result<()> {
    let mut h: HashMap<&str, Variant> = HashMap::from([("desktop-entry", Variant::from("suisoftware")), ("x-suissetux-app", Variant::from(m.ziel.as_str()))]);
    // Die Knöpfe „Neu starten“ und „Später“ setzt der Desktop
    if m.neustart { h.insert("x-suissetux-neustart", Variant::from(true)); }
    if let Some((b, hoch, p)) = m.bild { h.insert("image-data", Variant::from((b as i32, hoch as i32, b as i32 * 4, true, 8i32, 4i32, p))); }
    let nichts: Vec<&str> = Vec::new(); let text = m.text.replace('&', "&amp;").replace('<', "&lt;");
    zbus::Connection::session().await?.call_method(Some(N), "/org/freedesktop/Notifications", Some(N), "Notify", &("Sui-Software", 0u32, "suisoftware", m.titel.as_str(), text.as_str(), nichts, h, -1i32)).await?; Ok(())
}
/// Wartet kurz, bis der Desktop sie hat: Ohne Fenster beendet sich das Programm gleich danach
pub async fn senden(m: Mitteilung) {
    match tokio::time::timeout(Duration::from_secs(3), rufen(m)).await { Ok(Ok(())) => {} Ok(Err(e)) => eprintln!("Mitteilung: {e}"), Err(_) => eprintln!("Mitteilung: keine Antwort") }
}
