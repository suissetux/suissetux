// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suisoftware --stand`: was unter „Updates“ wartet, als eine Zeile JSON und ohne Fenster. Die Desktop-Oberfläche erinnert damit an Updates
//! und fragt beim Ausschalten, ob sie gleich eingespielt werden sollen. Gezählt wird mit denselben Regeln wie auf der Seite „Updates“, damit nie zwei verschiedene Zahlen zu sehen sind.
use crate::{app::{Daten, Laden, Neues, Umfang, neues_suchen}, umgebung};
use std::time::Duration;
use kern::{auftrag::{Art, zur_probe}, dauer::worte, ende::Vorschau, text::groesse};
pub fn aus(l: &Laden, n: &Neues, probe: bool) -> Vorschau {
    let n = l.kennzeichnen(n); let mut namen: Vec<String> = crate::app::gruppen(&n).iter().map(|z| l.zeilenname(z)).collect(); namen.extend(n.firmware.updates.iter().map(|u| crate::aktuell::firmware_name(&u.name)));
    let teile = n.teile(Umfang::Alles); let laden = n.laden_von(Umfang::Alles);
    Vorschau { zahl: n.zahl(), namen, neustart: l.neustart_fehlt(Some(&n)), sofort: n.zahl() > 0 && n.plan.weg.is_empty() && !probe, laden, umfang: if laden > 0 { groesse(laden) } else { String::new() }, sekunden: teile.summe().ceil() as u64, dauer: worte(teile.summe()), teile, passwort: n.firmware.updates.iter().any(|u| u.start), nur_firmware: n.zahl() > 0 && n.zahl_von(Umfang::System) == 0 }
}
/// Liegt in unserer Quelle etwas, das dieser PC noch nicht kennt? Geholt wird nur die kleine unterschriebene Liste (rund 1 KB), ohne jede Angabe zum PC. Darauf verlassen muss sich niemand: Geprüft und geladen wird danach von apt.
pub fn neues_da() -> bool {
    let Some(a) = kern::quelle::adresse() else { return false }; let Ok(r) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return false }; if r.block_on(crate::bus::getaktet()) { return false }
    let netz: ureq::Agent = ureq::Agent::config_builder().max_redirects(3).user_agent("suisoftware").timeout_global(Some(Duration::from_secs(15))).build().into();
    let Ok(t) = netz.get(format!("{a}/InRelease")).call().and_then(|mut x| x.body_mut().with_config().limit(256 * 1024).read_to_string()) else { return false }; fremd(&t, std::path::Path::new("/var/lib/apt/lists"))
}
/// apt legt die Liste unverändert ab. Verglichen wird der Inhalt, denn der Name der Datei hängt von der Adresse ab
fn fremd(t: &str, ordner: &std::path::Path) -> bool {
    t.starts_with("-----BEGIN PGP SIGNED MESSAGE-----") && !std::fs::read_dir(ordner).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().ends_with("InRelease")).any(|e| std::fs::read(e.path()).is_ok_and(|b| b == t.as_bytes()))
}
/// Sonst erneuert nur apt selbst die Listen, einmal am Tag. Zählte man bloss, was schon da ist, käme jede Meldung bis zu einen Tag zu spät
const FRISCH: Duration = Duration::from_secs(3 * 3600);
async fn listen_erneuern() {
    use iced::futures::StreamExt; if crate::bus::getaktet().await { return }
    let mut s = std::pin::pin!(crate::bus::ausfuehren(Art::Auffrischen, Vec::new(), Vec::new())); while let Some(l) = s.next().await { if let crate::bus::Lage::Fertig(e) = l && let Some(g) = e.grund { eprintln!("Listen: {g:?}") } }
}
/// `frisch`: zuerst die Listen erneuern, wenn sie älter sind oder in unserer Quelle etwas Neues liegt.
/// `false`, wenn sich der Stand gerade nicht feststellen lässt: Dann bleibt gültig, was bisher galt
pub fn ausgeben(frisch: bool) -> bool {
    let frisch = frisch && (kern::apt::zuletzt_geprueft().and_then(|z| z.elapsed().ok()).is_none_or(|d| d > FRISCH) || neues_da());
    let Ok(r) = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() else { return false };
    let n = r.block_on(async { if frisch { listen_erneuern().await } neues_suchen(false).await }); if n.grund.is_some() { eprintln!("Updates: {:?}", n.grund); return false }
    let mut l = Laden::leer(umgebung::aussehen()); l.daten = std::sync::Arc::new(Daten::laden(false)); println!("{}", serde_json::to_string(&aus(&l, &n, zur_probe())).unwrap_or_default()); true
}
#[cfg(test)]
mod tests {
    #[test] fn neue_liste_erkennen() {
        let o = std::env::temp_dir().join(format!("suisoftware-listen-{}", std::process::id())); std::fs::create_dir_all(&o).unwrap(); let (a, b) = ("-----BEGIN PGP SIGNED MESSAGE-----\nA", "-----BEGIN PGP SIGNED MESSAGE-----\nB");
        assert!(super::fremd(a, &o)); std::fs::write(o.join("x.ch_debian_._InRelease"), a).unwrap(); assert!(!super::fremd(a, &o) && super::fremd(b, &o));
        // Anmeldeseite eines WLANs oder Fehlerseite: nichts Neues
        assert!(!super::fremd("<html>", &o) && !super::fremd("", &o)); std::fs::remove_dir_all(o).unwrap();
    }
}
