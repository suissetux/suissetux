// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-staende: frühere Stände des Systems (nur auf Btrfs).
//!
//!   liste | anlegen [name] | loeschen <nr> | probe <nr> | werk-alles | behalten | nochmals | anhalten | weiter     Aufrufe des Menschen (Einstellungen, über pkexec)
//!   start | gut | pruefen | ansehen | anwaerter | installation | vor-paketen | nach-paketen | darf | abbestellen    Aufrufe des Systems
// SPDX-License-Identifier: GPL-3.0-or-later
use staende::{kern::*, kontrolle, probe, *};
use std::{fs, io::{self, Read}, path::Path, process::{Command, ExitCode, Stdio}, time::Duration};

/// Diese Pakete sind einzelne Programme; ihr Update allein ist kein Grund für einen Stand. Sechs Stände wären sonst nach sechs Firefox-Updates verbraucht
const NUR_APP: [&str; 13] = ["firefox", "thunderbird", "onlyoffice", "steam", "code", "claude", "google-chrome", "brave", "microsoft-edge", "signal-desktop", "spotify", "tzdata", "hunspell"];
/// Eine Zeile der Paketliste von apt (Fassung 2): „name alt < neu datei“
fn wichtig(z: &str) -> bool {
    let f: Vec<&str> = z.splitn(5, ' ').collect(); let [n, alt, _, neu, tat] = f[..] else { return false }; if tat == "**CONFIGURE**" { return false }
    if NUR_APP.iter().any(|a| n == *a || n.starts_with(&format!("{a}-"))) { return false }
    // Aktualisiert oder entfernt; ein neues Programm aus der Paketquelle ist harmlos, ausser es bringt Kernel oder Treiber. Ein fremdes .deb kennt niemand
    alt != "-" && alt != neu || ["linux-", "nvidia-"].iter().any(|p| n.starts_with(p)) || n.ends_with("-dkms") || (tat.ends_with(".deb") && !tat.starts_with("/var/cache/apt/archives/") && !tat.starts_with("/var/lib/suissetux/"))
}
fn eingerichtet() -> bool { Path::new(MERKER).join("eingerichtet").exists() && Path::new(ORT).join("zaehler").exists() }
fn merke(n: &str, t: &str) -> Erg<()> { schreiben(&Path::new(MERKER).join(n), t.as_bytes(), 0o644) }
/// Zählt als dasselbe Update: Seit der letzten Paketaktion ist wenig Zeit vergangen, und der Stand davor ist noch jung. Automatische Updates laufen in vielen kleinen Schritten
fn selbes_update(letzte: u64, stand: Option<u64>, jetzt: u64) -> bool { jetzt.saturating_sub(letzte) < 30 * 60 && stand.is_some_and(|s| jetzt.saturating_sub(s) < 3 * 3600) }

fn vor_paketen() -> Erg<()> {
    let mut t = String::new(); std::io::stdin().take(4 << 20).read_to_string(&mut t)?; if !eingerichtet() || laeuft().is_some() || !t.lines().any(wichtig) { return Ok(()) }
    let letzte = fs::read_to_string(Path::new(MERKER).join("letzte")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0); let l = Lage::oeffnen()?; let v = l.staende();
    merke("faellig", "ja\n")?;
    // Schon jetzt, nicht erst am Schluss: Geht mitten im Update der Strom weg, findet der dritte Start trotzdem den Weg zurück
    let zaehlen = || if let Err(e) = merker("sx_lauf", Some("neu")) { eprintln!("suissetux-staende: {e}") };
    if selbes_update(letzte, v.iter().find(|s| s.art == Art::Normal && s.anlass == Anlass::Update).map(|s| s.zeit), jetzt()) { zaehlen(); return Ok(()) }
    // Ein unterbrochenes Update wird fertig gemacht: Den Stand davor gibt es schon, und das halbe System ist keinen wert
    if v.iter().any(|s| s.art == Art::Normal && s.anlass == Anlass::Update && jetzt().saturating_sub(s.zeit) < 7 * 86_400) && kontrolle::halb() { println!("SuisseTux: Das vorige Update wird fertig gemacht, dafür braucht es keinen neuen Stand"); zaehlen(); return Ok(()) }
    let st = match l.anlegen(Art::Normal, Anlass::Update, "", &[]) { Ok(s) => s, Err(e) => { drop(l); zaehlen(); nachholen(); return Err(e) } }; drop(l); menue(None)?; zaehlen(); println!("SuisseTux: Stand {} vor dem Update festgehalten", st.nr); Ok(())
}
/// Ging das Anlegen schief, kann schon ein alter Stand weg sein. Das Bootmenü darf ihn nicht weiter anbieten
fn nachholen() { if let Err(e) = menue_nachholen() { eprintln!("suissetux-staende: {e}") } }
fn nach_paketen() -> Erg<()> {
    if !eingerichtet() || laeuft().is_some() || !Path::new(MERKER).join("faellig").exists() { return Ok(()) } kontrolle::veraltet(); merke("letzte", &format!("{}\n", jetzt()))?;
    // Ab jetzt zählt das Bootmenü Fehlstarts; der erste gelungene Start löscht das wieder
    merker("sx_lauf", Some("neu"))?;
    // Drei Minuten Ruhe abwarten, dann den Stand nach dem Update festhalten. Wird vorher ausgeschaltet, holt es der nächste Start nach
    let _ = Command::new("systemctl").args(["restart", "--no-block", "suissetux-staende-anwaerter.timer"]).stdin(Stdio::null()).status(); Ok(())
}
/// Gilt als gelungener Start: Die Anmeldung steht seit einer Weile
fn gut() -> Erg<()> {
    let steht = || tu(&["systemctl", "is-active", "display-manager.service"]).is_ok(); for _ in 0..60 { if steht() { break } std::thread::sleep(Duration::from_secs(2)) } std::thread::sleep(Duration::from_secs(20)); if !steht() { return fehler("Die Anmeldung läuft nicht") }
    if let Err(e) = kontrolle::ansehen() { eprintln!("suissetux-staende: {e}") } kontrolle::uebersicht()?;
    // Zur Probe gestartet, weil das System zweimal nicht hochkam: Der Zähler bleibt, bis das normale System wieder läuft. Sonst führte der nächste Start erneut ins Leere
    if laeuft().is_none() && merker_lesen("sx_lauf").is_some() { merker("sx_lauf", None)? }
    if laeuft().is_none() && let Ok(_s) = kontrolle::frei_von_paketen() && let Err(e) = menue_nachholen() { eprintln!("suissetux-staende: {e}") }
    if laeuft().is_none() && Path::new(MERKER).join("faellig").exists() { kontrolle::anwaerter()?; kontrolle::uebersicht()? } Ok(())
}
fn installation() -> Erg<()> { fs::create_dir_all(MERKER)?; merke("eingerichtet", "ja\n")?; let l = Lage::oeffnen()?; if l.staende().iter().any(|s| s.art == Art::Werk) { return Ok(()) } l.anlegen(Art::Werk, Anlass::Installation, "", &[])?; drop(l); menue(None) }
fn nr(a: Option<&String>) -> Erg<u32> { a.filter(|t| t.len() < 10).and_then(|t| t.parse().ok()).ok_or_else(|| io::Error::other("Nummer fehlt")) }

fn mensch(was: &str, a: &[String]) -> Erg<()> {
    let _s = kontrolle::frei_von_paketen()?;
    match was {
        "anlegen" => { if laeuft().is_some() { return fehler("Während der Probe nicht möglich") } let _r = Rahmen::neu(); let l = Lage::oeffnen()?; let r = l.anlegen(Art::Normal, Anlass::Hand, a.first().map_or("", |x| x), &[]); drop(l); if let Err(e) = r { nachholen(); return Err(e) } menue(None) }
        "loeschen" => { let _r = Rahmen::neu(); let l = Lage::oeffnen()?; let st = l.stand(nr(a.first())?)?; if st.art != Art::Normal { return fehler("Dieser Stand ist fest und lässt sich nicht löschen") } l.loeschen(st.nr)?; drop(l); if laeuft().is_none() { menue(None)? } Ok(()) }
        "probe" => probe::vormerken(&Lage::oeffnen()?, nr(a.first())?, false),
        "werk-alles" => { let l = Lage::oeffnen()?; let w = l.staende().into_iter().find(|s| s.art == Art::Werk).ok_or_else(|| io::Error::other("Der Werkzustand fehlt"))?; probe::vormerken(&l, w.nr, true) }
        "behalten" => { { let _r = Rahmen::neu(); let l = Lage::oeffnen()?; let Some(n) = laeuft().or_else(|| l.getauscht()) else { return fehler("Es läuft kein Stand zur Probe") }; l.behalten(n, false)? } let _ = fs::remove_file("/etc/.suissetux-shadow-vorher"); if merker_lesen("sx_lauf").is_some() { merker("sx_lauf", None)? } Ok(()) }
        // Nach dem automatischen Rückweg: das normale System beim nächsten Start noch einmal versuchen
        "nochmals" => merker("sx_lauf", None),
        "anhalten" => kontrolle::anhalten(true), "weiter" => kontrolle::anhalten(false), _ => fehler("Unbekannter Aufruf"),
    }
}
fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect(); let was = a.first().map_or("", |x| x.as_str());
    if was == "liste" { println!("{}", uebersicht_lesen().and_then(|u| serde_json::to_string_pretty(&u).ok()).unwrap_or_default()); return ExitCode::SUCCESS }
    let r = match was {
        // Während der Probe sperrt das jede Paketaktion: Sie schriebe Kernel und Bootmenü für ein System, das es nach dem Neustart vielleicht nicht mehr gibt
        "darf" => { if laeuft().is_some() { eprintln!("{}", gesperrt()); return ExitCode::from(1) } return ExitCode::SUCCESS }
        // Diese beiden dürfen nie eine Aktualisierung aufhalten
        "vor-paketen" => { if let Err(e) = vor_paketen() { eprintln!("suissetux-staende: {e}") } return ExitCode::SUCCESS } "nach-paketen" => { if let Err(e) = nach_paketen() { eprintln!("suissetux-staende: {e}") } let _ = kontrolle::uebersicht(); return ExitCode::SUCCESS }
        "start" => probe::start().and_then(|()| kontrolle::uebersicht()), "gut" => gut(), "installation" => installation(),
        "pruefen" => kontrolle::pruefen().map(|v| for b in v { println!("{} {}{}", if b.gut { "gut     " } else { "schlecht" }, b.was, if b.zusatz.is_empty() { String::new() } else { format!(" ({})", b.zusatz) }) }).and_then(|()| kontrolle::uebersicht()),
        // Ohne Passwort über suissetux-staende-abbestellen.service: Es nimmt nur zurück, was noch nicht begonnen hat
        "abbestellen" => Lage::oeffnen().and_then(|l| probe::abbestellen(&l)),
        "ansehen" => kontrolle::ansehen().and_then(|_| kontrolle::uebersicht()),
        "anwaerter" => if Path::new(MERKER).join("faellig").exists() { kontrolle::anwaerter() } else { Ok(()) }.and_then(|()| kontrolle::ansehen()).and_then(|_| kontrolle::uebersicht()),
        "anlegen" | "loeschen" | "probe" | "werk-alles" | "behalten" | "nochmals" | "anhalten" | "weiter" => mensch(was, &a[1..]).and_then(|()| kontrolle::uebersicht()),
        _ => { eprintln!("Aufruf: suissetux-staende liste | anlegen [name] | loeschen <nr> | probe <nr> | behalten | anhalten | weiter"); return ExitCode::from(2) }
    };
    match r { Ok(()) => ExitCode::SUCCESS, Err(e) => { eprintln!("suissetux-staende: {e}"); ExitCode::FAILURE } }
}
fn gesperrt() -> &'static str {
    let l = fs::read_to_string("/etc/locale.conf").unwrap_or_default(); let l = l.lines().find_map(|z| z.strip_prefix("LANG=")).unwrap_or("").trim_matches('"').to_owned();
    match l.get(..2) { Some("de") => "Ein früherer Stand läuft zur Probe. Entscheiden Sie zuerst unter Einstellungen, Wiederherstellung, ob Sie ihn behalten.", Some("fr") => "Un état antérieur est à l’essai. Décidez d’abord sous Paramètres, Restauration, si vous le conservez.", Some("it") => "È in prova uno stato precedente. Decida prima in Impostazioni, Ripristino, se mantenerlo.", _ => "An earlier state is running on trial. First decide under Settings, Recovery whether to keep it." }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn nur_grosse_aenderungen() {
        for z in ["linux-image-7.3.0-24-generic - < 7.3.0-24 /var/cache/apt/archives/l.deb", "libc6 2.43 < 2.43.1 /var/cache/apt/archives/l.deb", "vlc 3.0 > - **REMOVE**", "eset - < 1 /home/anna/eset.deb", "eset - < 1 /home/anna/Meine Dateien/eset 12.deb"] { assert!(wichtig(z), "{z}") }
        for z in ["firefox 161 < 162 /var/cache/apt/archives/f.deb", "firefox-l10n-de 161 < 162 /x.deb", "vlc - < 3.0 /var/cache/apt/archives/v.deb", "libc6 2.43 < 2.43 **CONFIGURE**", "VERSION 2", "", "APT::Architecture=amd64"] { assert!(!wichtig(z), "{z}") }
    }
    #[test] fn viele_schritte_sind_ein_update() { let j = 1_000_000; assert!(selbes_update(j - 60, Some(j - 600), j)); assert!(!selbes_update(j - 60, Some(j - 4 * 3600), j)); assert!(!selbes_update(j - 40 * 60, Some(j - 45 * 60), j)); assert!(!selbes_update(j - 60, None, j)) }
}
