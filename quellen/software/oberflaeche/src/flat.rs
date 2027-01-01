// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Flatpak läuft als Benutzer. Rechte prüft Flatpak selbst (polkit), Signaturen ebenso.
//! Heruntergeladene Dateien nimmt der Dienst: Dort genügt eine einzige Passwortfrage.
use iced::futures::{SinkExt, Stream, channel::mpsc};
use kern::{flatpak::Ort, terminal};
use std::{path::PathBuf, sync::atomic::AtomicU32};

#[derive(Clone, Debug, PartialEq)]
pub enum Was { Installieren(String), Entfernen(String), Aktualisieren(Vec<String>) }
#[derive(Clone, Debug)]
pub enum Lage { Anteil(Option<f32>), Fertig(Result<(), String>) }

static KIND: AtomicU32 = AtomicU32::new(0);
pub fn abbrechen() { terminal::abbrechen(&KIND) }
fn einmal(args: &[&str], melde: &mut dyn FnMut(Option<f32>)) -> Result<(), String> { terminal::flatpak(args, &KIND, melde) }

fn lauf(was: &Was, ort: Ort, melde: &mut dyn FnMut(Option<f32>)) -> Result<(), String> {
    let o = ort.schalter();
    let gut = |k: &String| kern::namen::flatpak(k);
    match was {
        Was::Installieren(k) if gut(k) => einmal(&["install", o, "flathub", k], melde),
        Was::Entfernen(k) if gut(k) => {
            einmal(&["uninstall", o, k], melde)?;
            // Laufzeiten, die nur diese App brauchte. Klappt das nicht, stört es nicht.
            let _ = einmal(&["uninstall", o, "--unused"], &mut |_| {});
            Ok(())
        }
        Was::Aktualisieren(v) if v.iter().all(gut) => { let mut a = vec!["update", o]; a.extend(v.iter().map(String::as_str)); einmal(&a, melde) }
        _ => Err(kern::sprache::t("Kennung ungültig").into()),
    }
}
pub fn ausfuehren(was: Was, orte: Vec<Ort>, fehlende_laufzeit: Option<String>) -> impl Stream<Item = Lage> {
    iced::stream::channel(32, async move |mut aus: mpsc::Sender<Lage>| {
        let mut melder = aus.clone();
        let r = tokio::task::spawn_blocking(move || {
            // Was für das ganze System installiert wird, ginge mit dem Ende der Probe wieder verloren
            if (orte.contains(&Ort::System) || fehlende_laufzeit.is_some()) && kern::auftrag::zur_probe() { return Err(kern::auftrag::SPERRE.into()) }
            let mut zuletzt = None;
            let mut melde = |a: Option<f32>| if a != zuletzt { zuletzt = a; let _ = melder.try_send(Lage::Anteil(a)); };
            for o in orte { lauf(&was, o, &mut melde)? }
            // Grafik-Laufzeit zum neuen NVIDIA-Treiber
            if let Some(n) = fehlende_laufzeit { lauf(&Was::Installieren(n), Ort::System, &mut melde)? }
            Ok(())
        }).await.unwrap_or_else(|e| Err(e.to_string()));
        let _ = aus.send(Lage::Fertig(r)).await;
    })
}
/// Holt den kleinen Verweis hinter „Install“ auf flathub.org und ähnlichen Seiten (`flatpak+https:`)
pub fn verweis_holen(adresse: &str) -> Option<PathBuf> {
    let netz: ureq::Agent = ureq::Agent::config_builder().https_only(true).max_redirects(3).user_agent("suisoftware").timeout_global(Some(std::time::Duration::from_secs(20))).build().into();
    let b = netz.get(adresse).call().ok()?.body_mut().with_config().limit(1 << 20).read_to_vec().ok()?;
    let p = kern::datei::ablage()?.join("verweis.flatpakref");
    std::fs::write(&p, b).ok()?;
    Some(p)
}
/// Katalog von Flathub holen oder erneuern
pub fn katalog() -> bool { kern::apt::befristet(std::process::Command::new("/usr/bin/flatpak").args(["update", "--appstream", "--system"]), std::time::Duration::from_secs(300)).is_ok_and(|o| o.status.success()) }
