// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Aufträge selbst: simulieren, prüfen, laden, einrichten
use crate::{Gemeinsam, werkzeug::{APT, LAUF, ausgabe, befehl, frei, kernfassung, lauf, sperren_abwarten, wachhalten}};
use kern::{apt, auftrag::{Art, CLAUDE, Ergebnis, Grund, Plan, Posten, Schritt}, dauer::{self, Tempo, Umfeld}, kwin, plan, quelle, schutz, treiber};
use std::{collections::HashSet, path::Path, sync::atomic::Ordering, time::Instant};

const MERKER: &str = "/var/lib/suissetux-software/geprueft";
/// Eigene Kopie der heruntergeladenen Datei. Sie gehört root, darum kann sie zwischen Prüfung und Einrichten niemand austauschen.
const DATEI: &str = "/var/cache/suissetux-software/datei.deb";
const FLATDATEI: &str = "/var/cache/suissetux-software/datei.flatpak";
const FLATHUB: &str = "/usr/share/flatpak/remotes.d/flathub.flatpakrepo";
// Claude Desktop, Angaben aus https://code.claude.com/docs/en/desktop-linux (gelesen am 28.12.2026).
// Der Schlüssel liegt im Paket; Fingerabdruck 31DD DE24 DDFA B679 F42D 7BD2 BAA9 29FF 1A7E CACE, gleich wie in der Anleitung.
// Diese Quelle gilt nur für den einen Lauf und liegt darum nicht in /etc: Das Paket richtet danach selbst seine Quelle samt
// Schlüssel und Eintrag für Hintergrund-Updates ein und nimmt beim Entfernen alles wieder mit.
const CLAUDE_LISTE: &str = "/run/suissetux-software/claude.list";
const CLAUDE_ORT: &str = "downloads.claude.ai/claude-desktop/apt/stable";
const CLAUDE_ZEILE: &str = "deb [arch=amd64 signed-by=/usr/share/suissetux/software/claude.asc] https://downloads.claude.ai/claude-desktop/apt/stable stable main\n";
const CLAUDE_VORRANG: &str = "/etc/apt/preferences.d/suissetux-claude";
const CLAUDE_REGEL: &str = "# Von Sui-Software: Von Anthropic kommt nur Claude Desktop. Verschwindet beim Entfernen von Claude.\nPackage: *\nPin: origin downloads.claude.ai\nPin-Priority: -1\n\nPackage: claude-desktop\nPin: origin downloads.claude.ai\nPin-Priority: 500\n";
/// Kleine Helfer der App, von Anthropic empfohlen: Symbol in der Leiste und Abschottung für „Code“. Bewusst ohne gnome-keyring (stört KWallet) und ohne QEMU.
const CLAUDE_DAZU: &[&str] = &["libayatana-appindicator3-1", "bubblewrap", "socat"];
/// Reste der früheren Terminal-App „Claude Code“: (Datei, Anfang der eigenen Fassung)
const CLAUDE_ALT: &[(&str, &str)] = &[("/etc/apt/sources.list.d/claude-code.sources", "# Von Sui-Software eingerichtet"), ("/etc/apt/preferences.d/claude-code", "# Aus dieser Quelle nur Claude Code")];
/// Früher Start der NVIDIA-Treiber, falls die Karte erst nach der Installation von SuisseTux dazukam (sonst schreibt es der Installer)
const NV_DRACUT: &str = "/etc/dracut.conf.d/61-suissetux-nvidia.conf";
const NV_MODPROBE: &str = "/etc/modprobe.d/suissetux-nvidia.conf";

fn namen(v: &[Posten]) -> Vec<String> { v.iter().map(|p| p.name.clone()).collect() }

async fn probe(args: &[&str]) -> Result<Plan, Grund> {
    let mut a = vec!["-s", "-y", "-q", "-o", "Debug::NoLocking=1"];
    a.extend(args);
    let (gut, t) = ausgabe("apt-get", &a).await;
    if !gut { eprintln!("Simulation {args:?}: {}", ende(&t, 12)); return Err(match plan::grund(&t) { Grund::Fehlgeschlagen if t.contains("Essential packages") || t.contains("essential packages") => Grund::Geschuetzt, Grund::Fehlgeschlagen if t.contains("unmet dependencies") || t.contains("Unable to satisfy") => Grund::Unvertraeglich, g => g }) }
    Ok(plan::lesen(&t))
}

/// Letzte Zeilen für die Einzelheiten einer Fehlermeldung
fn ende(t: &str, zeilen: usize) -> String {
    let v: Vec<&str> = t.lines().filter(|z| !z.trim().is_empty()).collect();
    kern::text::kuerzen(&v[v.len().saturating_sub(zeilen)..].join("\n"), 2000)
}

/// Plan und die Angaben für apt. Was apt vorhat, steht danach fest; verbotene Entfernungen sind gekennzeichnet.
pub async fn simulieren(art: Art, pakete: &[String]) -> Result<(Plan, Vec<String>), Grund> {
    let p: Vec<String> = pakete.to_vec();
    let kern = kernfassung();
    let gleich = |a: &[&str], n: &[String]| -> Vec<String> { a.iter().map(|s| s.to_string()).chain(n.iter().cloned()).collect() };
    let s = |v: &[String]| -> Vec<String> { v.to_vec() };
    let probe_v = async |a: &[String]| probe(&a.iter().map(String::as_str).collect::<Vec<_>>()).await;
    let (mut plan, args) = match art {
        Art::Installieren | Art::Aktualisieren if !p.is_empty() => {
            let q = p.clone();
            let da = tokio::task::spawn_blocking(move || apt::zeigen(&q)).await.map_err(|_| Grund::Fehlgeschlagen)?;
            // Genau dieser Name muss bekannt sein. Sonst deutet apt ihn als Muster oder „name-“ als Entfernen.
            for n in &p { match da.get(n) { None => return Err(Grund::Unbekannt), _ => {} } }
            let a = if art == Art::Installieren { gleich(&["install"], &p) } else { gleich(&["install", "--only-upgrade"], &p) };
            (probe_v(&a).await?, a)
        }
        Art::Aktualisieren => {
            let a = gleich(&["dist-upgrade"], &[]);
            let voll = probe_v(&a).await;
            match voll {
                Ok(x) if schutz::verletzt(&x, &kern).is_empty() => (x, a),
                // Kostete das volle Update etwas Wichtiges, gilt die vorsichtige Art: nichts entfernen, Rest zurückhalten
                _ => { let a = gleich(&["upgrade", "--with-new-pkgs"], &[]); (probe_v(&a).await?, a) }
            }
        }
        Art::Entfernen => {
            let da = tokio::task::spawn_blocking(apt::installiert).await.map_err(|_| Grund::Fehlgeschlagen)?;
            if p.iter().any(|n| !da.contains_key(n)) { return Err(Grund::Unbekannt) }
            let einfach = gleich(&["remove"], &p);
            let zusatz: Vec<String> = da.keys().filter(|n| !p.contains(n) && p.iter().any(|a| kern::namen::zubehoer(a, n))).cloned().collect();
            let gewollt = Plan { weg: p.iter().map(|n| Posten { name: n.clone(), ..Default::default() }).collect(), ..Default::default() };
            let nur = probe_v(&einfach).await.map_err(|g| if schutz::verletzt(&gewollt, &kern).is_empty() { g } else { Grund::Geschuetzt })?;
            // Was erst dadurch überflüssig wird, geht mit; was schon vorher herumlag, bleibt
            let vorher: HashSet<String> = namen(&probe(&["autoremove"]).await.unwrap_or_default().weg).into_iter().collect();
            let voll = [s(&p), zusatz].concat();
            let mit = probe_v(&gleich(&["remove", "--auto-remove"], &voll)).await.unwrap_or_default();
            let extra: Vec<String> = namen(&mit.weg).into_iter().filter(|n| !vorher.contains(n) && !voll.contains(n) && kern::namen::paket(n)).collect();
            let alle = gleich(&["remove"], &[voll, extra].concat());
            match probe_v(&alle).await { Ok(x) if schutz::verletzt(&x, &kern).is_empty() && x.neu.is_empty() => (x, alle), _ => (nur, einfach) }
        }
        Art::Datei => { let a = gleich(&["install", DATEI], &[]); (probe_v(&a).await?, a) }
        Art::Reparieren => { let a = gleich(&["-f", "install"], &[]); (probe_v(&a).await?, a) }
        // Vor dem Lauf kennt apt die Quelle noch nicht
        Art::Claude if !Path::new(CLAUDE_LISTE).exists() => (Plan { neu: vec![Posten { name: CLAUDE.into(), herkunft: "Anthropic".into(), ..Default::default() }], ..Default::default() }, Vec::new()),
        Art::Claude => {
            let q: Vec<String> = CLAUDE_DAZU.iter().map(|s| s.to_string()).collect();
            let da = tokio::task::spawn_blocking(move || apt::zeigen(&q)).await.map_err(|_| Grund::Fehlgeschlagen)?;
            let dazu: Vec<String> = CLAUDE_DAZU.iter().filter(|n| da.contains_key(**n)).map(|s| s.to_string()).collect();
            let a = gleich(&["-o", &format!("Dir::Etc::sourcelist={CLAUDE_LISTE}"), "-o", "APT::Install-Recommends=false", "install", CLAUDE], &dazu);
            (probe_v(&a).await?, a)
        }
        Art::Treiber => {
            let z = tokio::task::spawn_blocking(|| treiber::Umfeld::lesen().ziel(&treiber::Stand::laden().gescheitert)).await.map_err(|_| Grund::Fehlgeschlagen)?;
            let Some(z) = z else { return Ok(Default::default()) };
            let a = gleich(&["-o", "APT::Install-Recommends=false", "install"], &z.pakete);
            (probe_v(&a).await?, a)
        }
        Art::Kwin => {
            let a = gleich(&["-o", "APT::Install-Recommends=false", "install", kwin::PAKET], &[]);
            let p = probe_v(&a).await?;
            if !p.leer() { (p, a) } else {
                let v: Vec<String> = kwin_alt().await?.iter().map(kwin::paketname).collect();
                if v.is_empty() { return Ok(Default::default()) }
                let a = gleich(&["remove"], &v);
                (probe_v(&a).await?, a)
            }
        }
        Art::Auffrischen | Art::Flathub | Art::Installieren => (Plan::default(), Vec::new()),
    };
    plan.geschuetzt = schutz::verletzt(&plan, &kern);
    if art == Art::Kwin {
        // Sonst gilt alles von SuisseTux als unentbehrlich; hier dürfen genau die überzähligen Fassungen gehen
        let alt = kwin_alt().await?;
        plan.geschuetzt.retain(|n| !kwin::fassung(n).is_some_and(|f| alt.contains(&f)));
        if !kwin::erlaubt(&plan, &alt) { eprintln!("KWin: Plan abgelehnt: {plan:?}"); return Err(Grund::Geschuetzt) }
    }
    if art == Art::Treiber && !plan.leer() && !treiber::erlaubt(&plan) { eprintln!("Treiber: Plan abgelehnt: {plan:?}"); return Err(Grund::Geschuetzt) }
    if art == Art::Aktualisieren && p.is_empty() && !plan.leer() { plan.reserve = reserve().await }
    let alle: Vec<String> = namen(&plan.neu).into_iter().chain(namen(&plan.hoch)).chain(namen(&plan.reserve)).collect();
    let (g, unterbrochen) = tokio::task::spawn_blocking(move || (apt::zeigen(&alle), apt::unterbrochen())).await.map_err(|_| Grund::Fehlgeschlagen)?;
    let fuer = |n: &str| g.get(n.split(':').next().unwrap_or(n)).cloned().unwrap_or_default();
    for x in plan.neu.iter_mut().chain(&mut plan.hoch) { x.groesse = fuer(&x.name).laden; plan.laden += x.groesse }
    for x in &mut plan.reserve { x.groesse = fuer(&x.name).laden }
    plan.belegt = plan.neu.iter().map(|x| fuer(&x.name).belegt as i64).sum();
    plan.unterbrochen = unterbrochen;
    Ok((plan, args))
}

/// Kernelpakete, die `notkernel` nach diesem Update einrichten würde. Sie brauchen Zeit und gehören darum in die Schätzung
async fn reserve() -> Vec<Posten> {
    let (gut, t) = ausgabe("/usr/lib/suissetux/notkernel", &["zeigen"]).await; if !gut { return Vec::new() }
    let da = tokio::task::spawn_blocking(apt::installiert).await.unwrap_or_default(); t.lines().map(str::trim).filter(|n| n.starts_with("linux-") && kern::namen::paket(n) && !da.contains_key(*n)).map(|n| Posten { name: n.into(), ..Default::default() }).collect()
}
/// Überzählige Fassungen des abgeschlossenen KWin
async fn kwin_alt() -> Result<Vec<kwin::Fassung>, Grund> {
    tokio::task::spawn_blocking(|| {
        let da: Vec<kwin::Fassung> = apt::installiert().keys().filter_map(|p| kwin::fassung(p)).collect();
        kwin::veraltet(&da, &kwinwahl::installiert(), &kwin::laufende(), &kwin::Stand::laden().gesehen, treiber::jetzt())
    }).await.map_err(|_| Grund::Fehlgeschlagen)
}

fn schlecht(grund: Grund, t: &str) -> Ergebnis { Ergebnis { gut: false, grund: Some(grund), einzelheiten: ende(t, 15), quellen: Vec::new() } }
fn gut() -> Ergebnis { Ergebnis { gut: true, grund: None, einzelheiten: String::new(), quellen: Vec::new() } }

/// Übernimmt die Datei und prüft sie nochmals selbst; auf die Angaben des Fensters kommt es nicht an
fn uebernehmen(quelle: std::fs::File, abdruck: &str, als: &str) -> Weiter<()> {
    use sha2::Digest;
    use std::{io::{Read, Seek, Write}, os::unix::fs::OpenOptionsExt};
    let f = |e: std::io::Error| (if e.kind() == std::io::ErrorKind::StorageFull { Grund::KeinPlatz } else { Grund::Fehlgeschlagen }, e.to_string());
    let groesse = quelle.metadata().map_err(f)?.len();
    if groesse > kern::datei::MAX_DEB { return Err((Grund::Datei, String::new())) }
    if frei("/var") < groesse + (200 << 20) { return Err((Grund::KeinPlatz, String::new())) }
    let ordner = Path::new(als).parent().unwrap_or(Path::new("/"));
    std::fs::create_dir_all(ordner).map_err(f)?;
    let _ = std::fs::remove_file(als);
    let mut ziel = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o644).open(als).map_err(f)?;
    let mut quelle = quelle;
    quelle.rewind().map_err(f)?;
    let (mut h, mut b, mut rest) = (sha2::Sha256::new(), vec![0u8; 1 << 20], quelle.take(groesse));
    loop {
        let n = rest.read(&mut b).map_err(f)?;
        if n == 0 { break }
        h.update(&b[..n]);
        ziel.write_all(&b[..n]).map_err(f)?;
    }
    ziel.sync_all().map_err(f)?;
    if !kern::datei::hex(&h.finalize()).eq_ignore_ascii_case(abdruck) { return Err((Grund::Datei, "Die Datei hat sich seit dem Ansehen verändert.".into())) }
    Ok(())
}
/// Eine Datei auf einem hängenden Netzlaufwerk darf den Dienst nicht für immer belegen
async fn geduld<T>(f: tokio::task::JoinHandle<T>) -> Result<T, String> { match tokio::time::timeout(std::time::Duration::from_secs(900), f).await { Ok(r) => r.map_err(|e| e.to_string()), Err(_) => Err("Die Datei lässt sich nicht lesen.".into()) } }
fn deb_uebernehmen(quelle: std::fs::File, abdruck: &str) -> Weiter<String> {
    uebernehmen(quelle, abdruck, DATEI)?;
    kern::datei::deb_felder(Path::new(DATEI)).map(|d| d.kennung).map_err(|e| (match e { kern::datei::Fehler::System => Grund::Geschuetzt, _ => Grund::Datei }, String::new()))
}

pub async fn ausfuehren(g: &Gemeinsam, art: Art, pakete: &[String], bestaetigt: &[String], datei: Option<(std::fs::File, String, bool)>) -> Ergebnis {
    if datei.is_some() { g.setzen(|s| s.schritt = Schritt::Pruefen).await }
    let datei = match datei {
        Some((f, a, true)) => {
            let r = flatpak_datei(g, f, a).await;
            let _ = std::fs::remove_file(FLATDATEI);
            return match r { Ok(()) => gut(), Err((grund, t)) => schlecht(if g.abbruch.load(Ordering::SeqCst) { Grund::Abgebrochen } else { grund }, &t) };
        }
        Some((f, a, false)) => Some((f, a)),
        None => None,
    };
    let geholt = match datei {
        Some((f, a)) => match geduld(tokio::task::spawn_blocking(move || deb_uebernehmen(f, &a))).await { Ok(Ok(n)) => { eprintln!("Datei übernommen: {n}"); Ok(()) } Ok(Err(e)) => Err(e), Err(e) => Err((Grund::Fehlgeschlagen, e.to_string())) },
        None => Ok(()),
    };
    let r = match geholt { Ok(()) => versuchen(g, art, pakete, bestaetigt).await, Err(e) => Err(e) };
    if art == Art::Datei { let _ = std::fs::remove_file(DATEI); }
    let e = match r { Ok(e) => e, Err((grund, t)) => schlecht(if g.abbruch.load(Ordering::SeqCst) { Grund::Abgebrochen } else { grund }, &t) };
    if art != Art::Auffrischen { claude_aufraeumen().await }
    for d in ["ausgabe.log", "status"] { let _ = std::fs::remove_file(format!("{LAUF}/{d}")); }
    e
}

type Weiter<T> = Result<T, (Grund, String)>;
fn ohne<T>(r: Result<T, Grund>) -> Weiter<T> { r.map_err(|g| (g, String::new())) }

async fn versuchen(g: &Gemeinsam, art: Art, pakete: &[String], bestaetigt: &[String]) -> Weiter<Ergebnis> {
    if art == Art::Flathub { return flathub(g).await }
    ohne(sperren_abwarten(g).await)?;
    if art == Art::Auffrischen { return Ok(auffrischen(g, &[]).await) }
    if tokio::task::spawn_blocking(apt::unterbrochen).await.unwrap_or(false) || art == Art::Reparieren { heilen(g).await?; if art == Art::Reparieren { return Ok(gut()) } }
    if art == Art::Claude && let Some(e) = claude_quelle(g).await? { return Ok(e) }
    if matches!(art, Art::Treiber | Art::Kwin) && treiber::akku() { return Err((Grund::Netzteil, String::new())) }
    g.setzen(|s| { s.schritt = Schritt::Pruefen; s.anteil = None; s.abbrechbar = true }).await;
    let (plan, args) = ohne(simulieren(art, pakete).await)?;
    // Hier hat `erlaubt` schon geprüft, dass nur die alte Treiberserie oder überzählige Fassungen von KWin weggehen
    let alt = namen(&plan.weg);
    let bestaetigt = if matches!(art, Art::Treiber | Art::Kwin) { &alt[..] } else { bestaetigt };
    pruefen(&plan, bestaetigt)?;
    if plan.leer() { return Ok(gut()) }
    if frei("/var").min(frei("/usr")) < plan.laden + plan.belegt.max(0) as u64 + (200 << 20) { return Err((Grund::KeinPlatz, String::new())) }
    if (art == Art::Treiber || plan.neustart.iter().any(|n| n.starts_with("linux-image-"))) && frei("/boot") < 350 << 20 { return Err((Grund::StartbereichVoll, String::new())) }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if art != Art::Entfernen {
        g.setzen(|s| { s.schritt = Schritt::Laden; s.anteil = Some(0.0); s.abbrechbar = true }).await;
        let seit = Instant::now();
        let (ok, t) = lauf(g, "apt-get", &[APT, &["--download-only"], &args].concat(), (0.0, 0.5), true).await;
        if g.abbruch.load(Ordering::SeqCst) { return Err((Grund::Abgebrochen, String::new())) }
        if !ok { return Err((plan::grund(&t), t)) }
        messen(|x| x.geladen(zu_laden(&t), seit.elapsed().as_secs_f64()));
    }
    ohne(sperren_abwarten(g).await)?;
    // Zwischen Bestätigung und Einrichten kann viel Zeit liegen: nochmals simulieren
    let (jetzt, _) = ohne(simulieren(art, pakete).await)?;
    pruefen(&jetzt, bestaetigt)?;
    if g.abbruch.load(Ordering::SeqCst) { return Err((Grund::Abgebrochen, String::new())) }
    let _wach = wachhalten(g).await;
    let vorher = if art == Art::Treiber { Some(treiber_vorher().await) } else { None };
    let von = if art == Art::Entfernen { 0.0 } else { 0.5 };
    g.setzen(|s| { s.schritt = Schritt::Einrichten; s.anteil = Some(von); s.abbrechbar = false }).await;
    let nie: &[&str] = if jetzt.weg.is_empty() { &["-o", "APT::Get::Remove=false"] } else { &[] };
    let (seit, umfeld) = (Instant::now(), Umfeld::lesen());
    let (ok, t) = lauf(g, "apt-get", &[APT, nie, &args].concat(), (von, 1.0), false).await;
    if ok && art != Art::Entfernen { messen(|x| x.eingerichtet(dauer::grundwert(jetzt.neu.iter().chain(&jetzt.hoch), &umfeld), seit.elapsed().as_secs_f64(), umfeld.kerne)) }
    if !ok {
        // Ein Paketskript kann einmalig scheitern: fertigstellen und nachsehen, ob noch etwas offen ist
        let halb = tokio::task::spawn_blocking(apt::unterbrochen).await.unwrap_or(false);
        let geheilt = halb && heilen(g).await.is_ok() && simulieren(art, pakete).await.map_or(art == Art::Entfernen, |(p, _)| p.leer());
        if !geheilt { if let Some(v) = &vorher { treiber_zurueck(g, v).await } return Err((plan::grund(&t), t)) }
    }
    if let Some(v) = &vorher && let Err(e) = treiber_fertig(g, v).await { treiber_zurueck(g, v).await; return Err(e) }
    // Mit den Systemteilen kann ein neuer Notkernel gekommen sein
    if art != Art::Entfernen { let (ok, t) = lauf(g, "/usr/lib/suissetux/notkernel", &[], (1.0, 1.0), false).await; if !ok { eprintln!("Notkernel: {}", ende(&t, 4)) } }
    if art != Art::Entfernen { let _ = ausgabe("apt-get", &["clean"]).await; }
    Ok(gut())
}

/// Gemessenes festhalten, damit die nächste Zeitangabe besser stimmt. Klappt das nicht, stört es nicht
fn messen(f: impl FnOnce(&mut Tempo)) { let mut t = Tempo::lesen(); f(&mut t); let _ = std::fs::create_dir_all("/var/lib/suissetux-software"); if let Err(e) = t.sichern() { eprintln!("Tempo: {e}") } }
/// „Need to get 412 MB of archives.“ oder „Need to get 0 B/50.1 MB of archives.“: Was schon da ist, zählt nicht
fn zu_laden(t: &str) -> u64 {
    let Some(z) = t.lines().find_map(|z| z.strip_prefix("Need to get ")) else { return 0 }; let mut w = z.split([' ', '/']); let (zahl, art) = (w.next().unwrap_or("").replace(',', "").parse::<f64>().unwrap_or(0.0), w.next().unwrap_or(""));
    (zahl * match art { "kB" => 1e3, "MB" => 1e6, "GB" => 1e9, _ => 1.0 }) as u64
}

/// Alles, was wegfällt, muss bestätigt sein, und nichts Wichtiges darf darunter sein
pub fn pruefen(p: &Plan, bestaetigt: &[String]) -> Weiter<()> {
    if !p.geschuetzt.is_empty() { return Err((Grund::Geschuetzt, p.geschuetzt.join(", "))) }
    let offen: Vec<&str> = p.weg.iter().map(|x| x.name.as_str()).filter(|n| !bestaetigt.iter().any(|b| b == n)).collect();
    if offen.is_empty() { Ok(()) } else { Err((Grund::PlanGeaendert, offen.join(", "))) }
}

/// Der Startwächter kennt Änderungen an den Startdateien nur über die Haken von apt (`90suissetux-startwaechter`). Ruft dieser Dienst dpkg selbst auf, meldet er sich gleich an und ab;
/// sonst gäbe es beim nächsten Mal eine falsche Warnung wegen eines neuen Startabbilds
async fn waechter(was: &str) {
    const PFAD: &str = "/usr/lib/suissetux/startwaechter";
    if std::path::Path::new("/dev/mapper/cryptroot").exists() && std::path::Path::new(PFAD).exists() { let _ = ausgabe(PFAD, &[was]).await; }
}
async fn fertigstellen(g: &Gemeinsam) -> (bool, String) {
    waechter("vorher").await;
    let r = lauf(g, "dpkg", &["--configure", "-a", "--force-confdef", "--force-confold"], (0.0, 0.0), false).await;
    waechter("nachher").await; r
}

/// Stellt einen abgebrochenen Vorgang fertig: erst dpkg, dann fehlende Abhängigkeiten
async fn heilen(g: &Gemeinsam) -> Weiter<()> {
    eprintln!("Unterbrochener Vorgang gefunden, stelle ihn fertig");
    let _wach = wachhalten(g).await;
    g.setzen(|s| { s.schritt = Schritt::Reparieren; s.anteil = None; s.abbrechbar = false }).await;
    // Scheitert der erste Anlauf an fehlenden Abhängigkeiten, hilft apt danach
    let (_, t) = fertigstellen(g).await;
    halbe_erneuern(g).await?;
    let (p, _) = ohne(simulieren(Art::Reparieren, &[]).await)?;
    if !p.geschuetzt.is_empty() { return Err((Grund::Geschuetzt, p.geschuetzt.join(", "))) }
    if !p.leer() {
        let nie: &[&str] = if p.weg.is_empty() { &["-o", "APT::Get::Remove=false"] } else { &[] };
        let (ok, t) = lauf(g, "apt-get", &[APT, nie, &["-f", "install"]].concat(), (0.0, 1.0), false).await;
        if !ok { return Err((plan::grund(&t), t)) }
        let _ = fertigstellen(g).await;
    }
    if !tokio::task::spawn_blocking(apt::unterbrochen).await.unwrap_or(false) { return Ok(()) }
    // Lässt sich eine Fassung nicht einrichten, blockiert sie sonst auch das Update, das sie repariert: Liegt eine neuere bereit, kommt sie zuerst
    let offen = apt::uneingerichtet(&ausgabe("dpkg-query", &["-W", "-f", apt::HALBE]).await.1); let n: Vec<&str> = offen.iter().map(String::as_str).collect();
    let neuer = [APT, &["-o", "APT::Get::Remove=false", "install", "--only-upgrade"], &n[..]].concat();
    if !n.is_empty() && ausgabe("apt-get", &[&["-s"], &neuer[..]].concat()).await.1.lines().any(|z| z.starts_with("Inst ")) {
        eprintln!("Lässt sich nicht einrichten, wird durch die neuere Fassung ersetzt: {}", n.join(" ")); let (_, t) = lauf(g, "apt-get", &neuer, (0.0, 1.0), false).await;
        if !tokio::task::spawn_blocking(apt::unterbrochen).await.unwrap_or(false) { return Ok(()) } return Err((plan::grund(&t), t))
    }
    Err((Grund::Fehlgeschlagen, t))
}

/// Fiel der Strom mitten im Entpacken aus, muss das Paket nochmals eingespielt werden (die Datei liegt meist noch im Zwischenspeicher)
async fn halbe_erneuern(g: &Gemeinsam) -> Weiter<()> {
    let (neu, weg) = apt::halbe(&ausgabe("dpkg-query", &["-W", "-f", apt::HALBE]).await.1);
    if !weg.is_empty() {
        let geschuetzt = schutz::verletzt(&Plan { weg: weg.iter().map(|n| Posten { name: n.clone(), ..Default::default() }).collect(), ..Default::default() }, &kernfassung());
        let n: Vec<&str> = weg.iter().map(String::as_str).filter(|n| !geschuetzt.iter().any(|x| x == n)).collect();
        if !n.is_empty() { waechter("vorher").await; let _ = lauf(g, "dpkg", &[&["--remove", "--force-remove-reinstreq"], &n[..]].concat(), (0.0, 0.0), false).await; waechter("nachher").await }
    }
    if neu.is_empty() { return Ok(()) }
    eprintln!("Halb entpackt, wird neu eingespielt: {}", neu.join(" "));
    let n: Vec<&str> = neu.iter().map(String::as_str).collect();
    let (ok, t) = lauf(g, "apt-get", &[APT, &["-o", "APT::Get::Remove=false", "install", "--reinstall", "--only-upgrade"], &n[..]].concat(), (0.0, 1.0), false).await;
    if ok { return Ok(()) }
    // Hängt etwas zusammen, das nur das ganze Update löst, entscheidet die Prüfung am Schluss
    match plan::grund(&t) { gr @ (Grund::KeinNetz | Grund::KeinPlatz | Grund::Signatur) => Err((gr, t)), _ => { eprintln!("Neu einspielen: {}", ende(&t, 6)); Ok(()) } }
}

async fn auffrischen(g: &Gemeinsam, zusatz: &[&str]) -> Ergebnis {
    g.setzen(|s| { s.schritt = Schritt::Quellen; s.anteil = None; s.abbrechbar = zusatz.is_empty() }).await;
    if zusatz.is_empty() { match tokio::task::spawn_blocking(quelle::abgleichen).await { Ok(Ok(true)) => eprintln!("Quelle von SuisseTux: {}", quelle::adresse().unwrap_or_else(|| "keine".into())), Ok(Ok(false)) | Err(_) => {} Ok(Err(e)) => eprintln!("Quelle von SuisseTux: {e}") } }
    let (ok, t) = lauf(g, "apt-get", &[APT, zusatz, &["update"]].concat(), (0.0, 1.0), zusatz.is_empty()).await;
    if g.abbruch.load(Ordering::SeqCst) { return schlecht(Grund::Abgebrochen, "") }
    let mut quellen = nicht_erreicht(&t);
    // Die eigene Quelle ist von Anfang an eingetragen. Liegt dort noch nichts (404), ist das kein Fehler, den jemand beheben müsste
    let eigene = quelle::adresse(); let leer = eigene.as_deref().is_some_and(|a| noch_leer(&t, a));
    if leer { let o = eigene.as_deref().and_then(quelle::ort); quellen.retain(|q| Some(q.trim_start_matches(kern::auftrag::FALSCH)) != o) } let ok = ok || leer && quellen.is_empty();
    let etwas = t.lines().any(|z| z.starts_with("Hit:") || z.starts_with("Get:"));
    if !etwas { return Ergebnis { quellen, ..schlecht(if ok { Grund::KeinNetz } else { plan::grund(&t) }, &t) } }
    if zusatz.is_empty() { let _ = std::fs::create_dir_all("/var/lib/suissetux-software").and_then(|_| std::fs::write(MERKER, "")); }
    if !ok && quellen.is_empty() { return schlecht(plan::grund(&t), &t) }
    Ergebnis { quellen, ..gut() }
}
/// Antwortet die Quelle, aber dort liegt (noch) nichts? apt schreibt die Adresse mit oder ohne Schrägstrich am Ende und die 404 erst auf der Zeile danach
fn noch_leer(t: &str, a: &str) -> bool {
    let a = a.trim_end_matches('/');
    t.lines().any(|z| z.starts_with("E: The repository '") && [" ./ Release'", "/ ./ Release'"].iter().any(|e| z.contains(&format!("'{a}{e}"))) && (z.contains("does not have a Release file") || z.contains("no longer has a Release file")))
}
/// Rechnernamen der Quellen, die apt nicht laden konnte, auch wenn nur eine Zeile «Err:» davon erzählt (sobald eine andere Quelle einen Fehler auslöst, lässt apt die Zusammenfassung weg). War die Quelle da, aber ihre Unterschrift falsch, steht [`kern::auftrag::FALSCH`] davor
fn nicht_erreicht(t: &str) -> Vec<String> {
    let mut v: Vec<(String, bool)> = t.lines().filter(|z| ["W: ", "E: ", "Err:"].iter().any(|a| z.starts_with(a))).filter_map(|z| z.split_whitespace().find_map(|w| w.trim_start_matches('\'').split_once("://")).map(|(_, r)| (r.split(['/', '\'', ' ']).next().unwrap_or(r).to_string(), ["signature", "NO_PUBKEY", "BADSIG", "GPG error"].iter().any(|w| z.contains(w))))).collect();
    let falsch: std::collections::BTreeSet<String> = v.iter().filter(|q| q.1).map(|q| q.0.clone()).collect();
    let mut v: Vec<String> = v.drain(..).map(|(q, _)| if falsch.contains(&q) { format!("{}{q}", kern::auftrag::FALSCH) } else { q }).collect();
    v.sort();
    v.dedup();
    v
}

/// Ganz oder gar nicht schreiben
fn schreiben(p: &str, t: &str) -> std::io::Result<()> {
    let neu = format!("{p}.neu");
    std::fs::write(&neu, t)?;
    std::fs::File::open(&neu)?.sync_all()?;
    std::fs::rename(neu, p)
}
/// Quelle von Anthropic für diesen Lauf bereitlegen und nur sie laden
async fn claude_quelle(g: &Gemeinsam) -> Weiter<Option<Ergebnis>> {
    // Hat jemand die Quelle selbst eingetragen, gilt seine: Zwei Einträge mit verschiedenen Schlüsseln lehnt apt ab
    let eigene = std::fs::read_dir("/etc/apt/sources.list.d").into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.lines().any(|z| !z.trim_start().starts_with('#') && z.contains(CLAUDE_ORT))));
    let haupt = std::fs::read_to_string("/etc/apt/sources.list").unwrap_or_default();
    let schreib = |p: &str, t: &str| schreiben(p, t).map_err(|e| (Grund::Fehlgeschlagen, e.to_string()));
    let _ = std::fs::create_dir_all(LAUF);
    schreib(CLAUDE_VORRANG, CLAUDE_REGEL)?;
    schreib(CLAUDE_LISTE, &format!("{haupt}\n{}", if eigene { "" } else { CLAUDE_ZEILE }))?;
    if eigene { return Ok(None) }
    let nur = format!("{LAUF}/claude-nur.list");
    schreib(&nur, CLAUDE_ZEILE)?;
    let e = auffrischen(g, &["-o", &format!("Dir::Etc::sourcelist={nur}"), "-o", "Dir::Etc::sourceparts=-", "-o", "APT::Get::List-Cleanup=0"]).await;
    let _ = std::fs::remove_file(nur);
    if !e.gut || !e.quellen.is_empty() { return Ok(Some(Ergebnis { gut: false, grund: e.grund.or(Some(Grund::KeinNetz)), ..e })) }
    Ok(None)
}
/// Ohne Claude keine Spur von Anthropic. Nur eigene Dateien, nie eine von Hand angelegte.
async fn claude_aufraeumen() {
    let _ = std::fs::remove_file(CLAUDE_LISTE);
    let offen = Path::new(CLAUDE_VORRANG).exists() || CLAUDE_ALT.iter().any(|(p, _)| Path::new(p).exists());
    if !offen { return }
    let Ok(da) = tokio::task::spawn_blocking(apt::installiert).await else { return };
    if da.is_empty() { return }
    if !da.contains_key(CLAUDE) && std::fs::read_to_string(CLAUDE_VORRANG).is_ok_and(|t| t == CLAUDE_REGEL) { let _ = std::fs::remove_file(CLAUDE_VORRANG); }
    // Wer die Terminal-App noch hat, bekommt weiter ihre Updates
    if !da.contains_key("claude-code") { for (p, anfang) in CLAUDE_ALT { if std::fs::read_to_string(p).is_ok_and(|t| t.starts_with(anfang)) { let _ = std::fs::remove_file(p); } } }
}

/// Stand vor dem Wechsel: Fassung, alle Pakete von NVIDIA mit ihrer Fassung und eigene Dateien, die neu dazukommen
struct Vorher { version: String, pakete: Vec<String>, neu: Vec<&'static str>, kernel: Vec<String>, merkmal: String }
async fn treiber_vorher() -> Vorher {
    let (version, pakete, kernel, merkmal) = tokio::task::spawn_blocking(|| {
        let u = treiber::Umfeld::lesen();
        // Alles, was dieselbe Fassung trägt wie der Treiber, gehört dazu
        let da = u.installiert().unwrap_or_default().to_string();
        let pakete = u.da.iter().filter(|(_, v)| !da.is_empty() && **v == da).map(|(p, v)| format!("{p}={v}")).collect();
        (kern::version::kurz(&da), pakete, u.kernel(), u.merkmal())
    }).await.unwrap_or_default();
    // Muss vor dem Einrichten da sein: Das Startabbild entsteht dabei neu
    let mut neu = Vec::new();
    let schon = std::fs::read_dir("/etc/dracut.conf.d").into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("nvidia_drm")));
    if !schon && schreiben(NV_DRACUT, "# Von Sui-Software: NVIDIA-Treiber schon im Startabbild laden\nforce_drivers+=\" nvidia nvidia_modeset nvidia_uvm nvidia_drm \"\n").is_ok() { neu.push(NV_DRACUT) }
    let gesetzt = ["/etc/modprobe.d", "/usr/lib/modprobe.d"].iter().flat_map(|o| std::fs::read_dir(o).into_iter().flatten().flatten()).any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.lines().any(|z| z.starts_with("options nvidia_drm") && z.contains("fbdev=1"))));
    if !gesetzt && schreiben(NV_MODPROBE, "options nvidia_drm modeset=1 fbdev=1\noptions nvidia NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\n").is_ok() { neu.push(NV_MODPROBE) }
    Vorher { version, pakete, neu, kernel, merkmal }
}
/// Hat der Kernel, der gerade läuft, sein neues, unterschriebenes Modul? Sonst zurück auf die bisherige Fassung.
/// Der Notkernel darf fehlen: Das Bootmenü nimmt nie einen Kernel ohne Modul als Vorgabe.
async fn treiber_fertig(g: &Gemeinsam, v: &Vorher) -> Weiter<()> {
    let soll = tokio::task::spawn_blocking(|| treiber::Umfeld::lesen().installiert().map(kern::version::kurz)).await.ok().flatten().unwrap_or_default();
    let (mut fehlt, mut gut) = (Vec::new(), 0);
    for k in &v.kernel {
        let feld = async |f: &str| ausgabe("modinfo", &["-k", k, "-F", f, "nvidia"]).await.1.trim().to_string();
        let (version, wer) = (feld("version").await, feld("signer").await);
        if version == soll && !wer.is_empty() { gut += 1 } else { fehlt.push(format!("{k}: Modul „{version}“ statt „{soll}“, unterschrieben von „{wer}“")) }
    }
    let laeuft = rustix::system::uname().release().to_string_lossy().into_owned();
    if soll.is_empty() || gut == 0 || fehlt.iter().any(|f| f.starts_with(&format!("{laeuft}:"))) { return Err((Grund::Fehlgeschlagen, fehlt.join("\n"))) }
    for f in &fehlt { eprintln!("Treiber: {f}") }
    // Der neue Treiber gehört auch ins Startabbild, sonst lädt der nächste Start noch den alten
    let (ok, t) = startdateien_neu(g).await;
    if !ok { return Err((Grund::Fehlgeschlagen, ende(&t, 8))) }
    let mut s = treiber::Stand::laden();
    (s.lage, s.version, s.wartet, s.gescheitert) = (treiber::Lage::Eingespielt, soll.clone(), None, String::new());
    s.neu = Some((v.version.clone(), soll, treiber::jetzt()));
    if let Err(e) = s.sichern() { eprintln!("Treiberstand: {e}") }
    Ok(())
}
/// Startabbilder und Bootmenü neu, ausserhalb von apt: Der Startwächter muss es wissen, sonst warnte er beim nächsten Start vor dem neuen Startabbild.
/// `update-grub` nimmt die Sperre des Bootmenüs selbst: Hielten wir sie noch, warteten beide aufeinander
async fn startdateien_neu(g: &Gemeinsam) -> (bool, String) {
    let sperre = startdateien().await; waechter("vorher").await; let r = lauf(g, "dracut", &["--force", "--regenerate-all"], (0.9, 1.0), false).await;
    drop(sperre); let _ = lauf(g, "update-grub", &[], (1.0, 1.0), false).await; waechter("nachher").await; r
}
/// Solange wir Startabbilder und Bootmenü neu schreiben, hält `suissetux-staende` keinen Stand fest: Er enthielte sonst ein halb geschriebenes Startabbild. Dieselben zwei Sperren in derselben Reihenfolge wie dort
async fn startdateien() -> Vec<std::fs::File> {
    use std::os::unix::fs::DirBuilderExt; const ORT: &str = "/run/suissetux-staende"; let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(ORT);
    let mut v = vec![]; for n in ["schloss", "menue"] {
        let Ok(f) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(format!("{ORT}/{n}")) else { continue };
        // Ein Stand ist in Sekunden fertig; hängt dort etwas, geht es nach zwei Minuten trotzdem weiter
        for _ in 0..240 { if f.try_lock().is_ok() { break } tokio::time::sleep(std::time::Duration::from_millis(500)).await } v.push(f)
    } v
}
async fn treiber_zurueck(g: &Gemeinsam, v: &Vorher) {
    eprintln!("Treiber: zurück auf {}", v.version);
    let mut s = treiber::Stand::laden(); s.gescheitert.clone_from(&v.merkmal); let _ = s.sichern();
    for p in &v.neu { let _ = std::fs::remove_file(p); }
    if v.pakete.is_empty() { return }
    let p: Vec<&str> = v.pakete.iter().map(String::as_str).collect();
    // NVIDIA behält frühere Fassungen in der Quelle
    let (ok, t) = lauf(g, "apt-get", &[APT, &["-o", "APT::Install-Recommends=false", "--allow-downgrades", "install"], &p[..]].concat(), (0.0, 0.9), false).await;
    if !ok { eprintln!("Rückweg: {}", ende(&t, 8)) }
    let _ = startdateien_neu(g).await;
}

/// Heruntergeladene Datei für Flatpak. Die eigene Kopie wird nochmals gelesen: Sie muss gültig und, ausser beim Bündel, unterschrieben sein.
async fn flatpak_datei(g: &Gemeinsam, datei: std::fs::File, abdruck: String) -> Weiter<()> {
    use kern::datei::{Dateiart, Fehler};
    let d = geduld(tokio::task::spawn_blocking(move || {
        uebernehmen(datei, &abdruck, FLATDATEI)?;
        kern::datei::lesen(Path::new(FLATDATEI)).map_err(|e| (if e == Fehler::OhneUnterschrift { Grund::Signatur } else { Grund::Datei }, String::new()))
    })).await.map_err(|e| (Grund::Fehlgeschlagen, e))??;
    let a: Vec<String> = match d.art {
        Dateiart::Buendel => vec!["install", "--system", "--or-update", "--bundle", FLATDATEI],
        Dateiart::Verweis => vec!["install", "--system", "--or-update", "--from", FLATDATEI],
        // Flathub nur mit der Datei aus dem Paket: Schlüssel und Adresse stammen dann nicht aus dem Netz
        Dateiart::Quelle if d.flathub => vec!["remote-add", "--system", "--if-not-exists", "flathub", FLATHUB],
        Dateiart::Quelle => vec!["remote-add", "--system", "--if-not-exists", "--from", &d.kennung, FLATDATEI],
        Dateiart::Deb => return Err((Grund::Datei, String::new())),
    }.into_iter().map(String::from).collect();
    eprintln!("Flatpak-Datei übernommen: {}", d.kennung);
    // Die Laufzeit kommt meist von Flathub
    if d.art != Dateiart::Quelle && let Err((gr, t)) = flathub(g).await { eprintln!("Flathub: {gr:?} {t}") }
    let _wach = wachhalten(g).await;
    g.setzen(|s| { s.schritt = Schritt::Laden; s.anteil = None; s.abbrechbar = true }).await;
    let kind = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let (sender, mut anteile) = tokio::sync::mpsc::unbounded_channel();
    let k = kind.clone();
    let mut lauf = tokio::task::spawn_blocking(move || {
        let a: Vec<&str> = a.iter().map(String::as_str).collect();
        kern::terminal::flatpak(&a, &k, &mut |x| { let _ = sender.send(x); })
    });
    let mut takt = tokio::time::interval(std::time::Duration::from_millis(300));
    let r = loop {
        tokio::select! {
            r = &mut lauf => break r.map_err(|e| (Grund::Fehlgeschlagen, e.to_string()))?,
            _ = takt.tick() => {
                let mut neu = None;
                while let Ok(x) = anteile.try_recv() { neu = Some(x) }
                if let Some(x) = neu { g.setzen(|s| s.anteil = x).await }
                if g.abbruch.load(Ordering::SeqCst) { kern::terminal::abbrechen(&kind) }
            }
        }
    };
    r.map_err(|t| (kern::flatpak::grund(&t), t))
}
async fn flathub(g: &Gemeinsam) -> Weiter<Ergebnis> {
    g.setzen(|s| { s.schritt = Schritt::Quellen; s.anteil = None }).await;
    if !Path::new(FLATHUB).exists() { return Err((Grund::Unbekannt, FLATHUB.into())) }
    let o = befehl("flatpak").args(["remote-add", "--system", "--if-not-exists", "flathub", FLATHUB]).output().await.map_err(|e| (Grund::Fehlgeschlagen, e.to_string()))?;
    if o.status.success() { Ok(gut()) } else { Err((Grund::Fehlgeschlagen, String::from_utf8_lossy(&o.stderr).into_owned())) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ladegroesse() { let g = |t: &str| zu_laden(&format!("Reading package lists...\n{t}\nAfter this")); assert_eq!([g("Need to get 412 MB of archives."), g("Need to get 0 B/50.1 MB of archives."), g("Need to get 1,234 kB/2 MB of archives."), g("nichts")], [412_000_000, 0, 1_234_000, 0]) }
    fn p(n: &str) -> Posten { Posten { name: n.into(), ..Default::default() } }
    #[test]
    fn nur_bestaetigtes_geht_weg() {
        let plan = Plan { weg: vec![p("vlc"), p("vlc-data")], ..Default::default() };
        assert_eq!(pruefen(&plan, &["vlc".into()]).unwrap_err().0, Grund::PlanGeaendert);
        assert!(pruefen(&plan, &["vlc".into(), "vlc-data".into()]).is_ok());
        let plan = Plan { geschuetzt: vec!["sddm".into()], ..plan };
        assert_eq!(pruefen(&plan, &["vlc".into(), "vlc-data".into(), "sddm".into()]).unwrap_err().0, Grund::Geschuetzt);
    }
    #[test]
    fn quellen_mit_fehler() {
        let t = "Hit:1 http://a/ubuntu x InRelease\nW: Failed to fetch https://repo.steampowered.com/steam/dists/stable/InRelease  Could not connect\nE: The repository 'https://b.ch/x y InRelease' is not signed.\n";
        assert_eq!(nicht_erreicht(t), ["b.ch", "repo.steampowered.com"]);
        let t = "W: An error occurred during the signature verification. The repository is not updated and the previous index files will be used. OpenPGP signature verification failed: http://c.ch:8099 ./ InRelease: BAD\nW: Failed to fetch http://c.ch:8099/./InRelease  The following signatures were invalid\nW: Failed to fetch https://d.ch/InRelease  Could not connect\nW: Some index files failed to download.\n";
        assert_eq!(nicht_erreicht(t), ["!c.ch:8099", "d.ch"]);
        let t = "Err:3 http://tot.example/debian trixie InRelease\n  Could not resolve 'tot.example'\nErr:4 https://update.example/debian ./ Release\n  404  Not Found [IP: 192.0.2.1 443]\nE: The repository 'https://update.example/debian ./ Release' does not have a Release file.";
        assert_eq!(nicht_erreicht(t), ["tot.example", "update.example"]); for a in ["https://update.example/debian", "https://update.example/debian/"] { assert!(noch_leer(t, a), "{a}") }
        assert!(noch_leer(&t.replace("does not have", "no longer has"), "https://update.example/debian") && !noch_leer(t, "http://tot.example/debian") && !noch_leer(t, "https://update.example"));
    }
    #[test]
    fn claude_nur_von_anthropic() {
        assert!(CLAUDE_ZEILE.contains(&format!("https://{CLAUDE_ORT} stable main")) && CLAUDE_ZEILE.contains("signed-by=/usr/share/suissetux/software/claude.asc"));
        assert!(CLAUDE_REGEL.contains(&format!("Package: {CLAUDE}\nPin: origin downloads.claude.ai\nPin-Priority: 500")) && !CLAUDE_DAZU.contains(&"gnome-keyring"));
    }
}
