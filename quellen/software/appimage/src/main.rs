// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suissetux-appimage`: hält eingerichtete AppImages aktuell (Zeitgeber je Benutzer) und trägt gelöschte aus.
use appimage::{Buch, netz::Echt, quelle};
use std::process::{Command, ExitCode, Stdio};

fn getaktet() -> bool { Command::new("busctl").args(["get-property", "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager", "Metered"]).stderr(Stdio::null()).output().is_ok_and(|o| matches!(String::from_utf8_lossy(&o.stdout).trim(), "u 1" | "u 3")) }
/// Ein Satz auf dem Desktop, was sich geändert hat
fn melden(s: &str) { let _ = Command::new("busctl").args(["--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "Sui-Software", "0", "suisoftware", "Sui-Software", s, "0", "0", "--", "-1"]).stdout(Stdio::null()).stderr(Stdio::null()).status(); }
fn main() -> ExitCode {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if rustix::process::geteuid().is_root() { eprintln!("suissetux-appimage: bitte als normaler Benutzer starten"); return ExitCode::from(2) }
    let Some(b) = Buch::hier() else { eprintln!("HOME fehlt"); return ExitCode::FAILURE };
    match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--auffrischen"] => {
            if let Err(e) = b.abgleichen() { eprintln!("{e}") }
            if getaktet() { println!("Verbindung mit begrenzten Daten: später"); return ExitCode::SUCCESS }
            let n = Echt::default(); let mut neu = Vec::new();
            for e in b.ohne_quelle().into_iter().take(5) { match b.quelle_suchen(&n, &e.id, false) { Ok(x) => { println!("{}: Quelle gefunden, {}", x.name, x.quelle.map(|q| q.ort()).unwrap_or_default()); melden(&kern::sprache::tf("Für {} gibt es jetzt Updates direkt vom Hersteller. Einschalten können Sie sie in Sui-Software auf der Seite der App.", &x.name)) } Err(f) => eprintln!("{}: {f}", e.name) } }
            for e in b.lesen().into_iter().filter(appimage::Eintrag::darf_auto) {
                let r = if e.auto { b.aktualisieren(&n, &e.id, &mut |_| true).map(|x| if x.sha256 != e.sha256 { neu.push(format!("{} {}", x.name, x.version)) }) } else { b.pruefen(&n, &e.id).map(|_| ()) };
                match r { Ok(()) => println!("{}: gut", e.name), Err(f) => eprintln!("{}: {f}", e.name) }
            }
            if !neu.is_empty() { melden(&kern::sprache::tf("Aktualisiert: {}", &neu.join(", "))) }
        }
        // Beim Ausschalten oder Neustarten mit Updates: alles, wofür es Neues gibt, auch ohne „automatisch“. Wer das wählt, hat eben zugestimmt
        ["--alle"] => {
            if let Err(e) = b.abgleichen() { eprintln!("{e}") }
            let (n, mut schlecht) = (Echt::default(), false);
            for e in b.lesen().into_iter().filter(appimage::Eintrag::darf_auto) { match b.pruefen(&n, &e.id).and_then(|_| if b.lesen().iter().any(|x| x.id == e.id && x.neu.is_some()) { b.aktualisieren(&n, &e.id, &mut |_| true).map(|_| ()) } else { Ok(()) }) { Ok(()) => println!("{}: gut", e.name), Err(f) => { eprintln!("{}: {f}", e.name); schlecht = true } } }
            if schlecht { return ExitCode::FAILURE }
        }
        ["--abgleichen"] => match b.abgleichen() { Ok(weg) if !weg.is_empty() => { let _ = Command::new("suissetux-schale").arg("--vergessen").args(weg).status(); } Ok(_) => {} Err(e) => { eprintln!("{e}"); return ExitCode::FAILURE } },
        ["--liste"] => for e in b.lesen() { println!("{}\t{}\t{}\t{}\t{:?}", e.id, e.name, e.version, e.quelle.map(|q| q.ort()).unwrap_or_default(), e.herkunft) },
        // Zum Nachsehen: Was steht in der Datei, woher kommt sie?
        ["--zeigen", p] => {
            let p = std::path::Path::new(p);
            match appimage::lesen::lesen(p) {
                Ok(i) => { println!("Name: {}\nKennung: {}\nVersion: {}\nHersteller: {}\nLizenz: {}\nLogo: {}\nUpdate-Angabe: {}\nPrüfsumme: {}", i.name, i.kennung, i.version, i.hersteller, i.lizenz, i.bild.as_ref().map_or("keines", |b| if b.svg { "SVG" } else { "PNG" }), i.quelle, i.sha256);
                    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(); let f = appimage::finden::suchen(&Echt::default(), p, &i, &n, std::time::Instant::now() + std::time::Duration::from_secs(90), true); println!("Herkunft: {:?} {}\nQuelle: {:?}", f.herkunft, f.quelle.as_ref().map(|q| q.ort()).unwrap_or_default(), f.quelle); if let Some(q) = f.quelle { println!("Aktuell dort: {:?}", quelle::aktuelle(&Echt::default(), &q)) } }
                Err(e) => { eprintln!("{e}"); return ExitCode::FAILURE }
            }
        }
        ["--nennen", id, adresse] => match b.quelle_nennen(&Echt::default(), id, adresse) { Ok(e) => println!("{}: {:?} {:?}", e.name, e.herkunft, e.quelle), Err(f) => { eprintln!("{f}"); return ExitCode::FAILURE } },
        ["--suchen", id] => match b.quelle_suchen(&Echt::default(), id, true) { Ok(e) => println!("{}: {:?} {:?}", e.name, e.herkunft, e.quelle), Err(f) => { eprintln!("{f}"); return ExitCode::FAILURE } },
        // Zum Prüfen: was unter einer Adresse für eine Datei dieses Namens gefunden würde, ohne sie zu laden
        ["--ort", adresse, ref rest @ ..] => {
            let datei = rest.first().copied().unwrap_or("x86_64.AppImage"); let (name, version) = appimage::lesen::aus_dateiname(datei); let i = appimage::Inhalt { name, version, ..Default::default() };
            let seite = adresse.contains("/*/").then(|| quelle::Quelle::Seite { adresse: adresse.to_string(), muster: quelle::muster(datei), server: String::new() });
            let v = match quelle::aus_kopf(adresse).or(seite) { Some(q) => vec![q], None => match appimage::finden::aus_eingabe(&Echt::default(), adresse, &i, datei) { Ok(v) => v.into_iter().map(|x| x.0).collect(), Err(e) => { eprintln!("{e}"); return ExitCode::FAILURE } } };
            let mut da = false; for q in v { match quelle::aktuelle(&Echt::default(), &q) { Ok(x) => { da = true; println!("{}\t{}\t{}\t{}", q.ort(), x.version, x.groesse, x.adresse) } Err(e) => eprintln!("{}: {e}", q.ort()) } } if !da { return ExitCode::FAILURE }
        }
        _ => { eprintln!("suissetux-appimage --auffrischen | --alle | --abgleichen | --liste | --zeigen <Datei> | --suchen <App> | --nennen <App> <Adresse> | --ort <Adresse>"); return ExitCode::from(2) }
    }
    ExitCode::SUCCESS
}
