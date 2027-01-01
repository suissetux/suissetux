// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suisoftware --stand`: was unter „Updates“ wartet, als eine Zeile JSON und ohne Fenster. Die Desktop-Oberfläche erinnert damit an Updates
//! und fragt beim Ausschalten, ob sie gleich eingespielt werden sollen. Gezählt wird mit denselben Regeln wie auf der Seite „Updates“, damit nie zwei verschiedene Zahlen zu sehen sind.
use crate::{app::{Daten, Laden, Neues, Umfang, neues_suchen}, umgebung};
use kern::{auftrag::zur_probe, dauer::worte, ende::Vorschau, text::groesse};
pub fn aus(l: &Laden, n: &Neues, probe: bool) -> Vorschau {
    let n = l.kennzeichnen(n); let mut namen: Vec<String> = crate::app::gruppen(&n).iter().map(|z| l.zeilenname(z)).collect(); namen.extend(n.firmware.updates.iter().map(|u| crate::aktuell::firmware_name(&u.name)));
    let teile = n.teile(Umfang::Alles); let laden = n.laden_von(Umfang::Alles);
    Vorschau { zahl: n.zahl(), namen, neustart: l.neustart_fehlt(Some(&n)), sofort: n.zahl() > 0 && n.plan.weg.is_empty() && !probe, laden, umfang: if laden > 0 { groesse(laden) } else { String::new() }, sekunden: teile.summe().ceil() as u64, dauer: worte(teile.summe()), teile, passwort: n.firmware.updates.iter().any(|u| u.start), nur_firmware: n.zahl() > 0 && n.zahl_von(Umfang::System) == 0 }
}
/// `false`, wenn sich der Stand gerade nicht feststellen lässt: Dann bleibt gültig, was bisher galt
pub fn ausgeben() -> bool {
    let Ok(r) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return false };
    let n = r.block_on(neues_suchen(false)); if n.grund.is_some() { eprintln!("Updates: {:?}", n.grund); return false }
    let mut l = Laden::leer(umgebung::aussehen()); l.daten = std::sync::Arc::new(Daten::laden(false)); println!("{}", serde_json::to_string(&aus(&l, &n, zur_probe())).unwrap_or_default()); true
}
