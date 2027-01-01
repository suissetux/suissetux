// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suissetux-kwin pruefen`: hält das abgeschlossene KWin unter `/opt/suissetux-kwin` aktuell. Zweimal täglich vom Zeitgeber gestartet.
//! Entscheidet hier, ob es passt (Strom, Netz); installiert und aufgeräumt wird im Dienst von Sui-Software, damit nie zwei Vorgänge zugleich laufen.
//! Eine neue Fassung wirkt ab der nächsten Anmeldung. Läuft sie nicht, nimmt die Sitzung von selbst die vorherige, zuletzt das KWin von Debian.
mod bote;
use bote::{ausfuehren, geduldig, getaktet, listen};
use kern::{auftrag::{Art, Grund, Plan}, kwin::{self, Fassung, Lage, Stand}, quelle, treiber};
use std::{os::unix::process::CommandExt, process::Stdio, time::{Duration, Instant}};
use zbus::Connection;

/// `kwin_wayland --version` lädt alle Bibliotheken und öffnet nichts. Ohne Rechte, wie später in der Sitzung
fn laeuft_hier(f: &Fassung) -> bool {
    const NIEMAND: u32 = 65534;
    let mut k = std::process::Command::new(f.ordner().join("bin/kwin_wayland"));
    k.arg("--version").env_clear().env("QT_QPA_PLATFORM", "offscreen").env("HOME", "/nonexistent").env("LC_ALL", "C.UTF-8")
        // Dieselbe Umgebung wie in der Sitzung: Davon hängt ab, was Qt beim Anlaufen lädt. Ohne persönlichen Ordner meldete KDE sonst fehlende Schreibrechte in einem Fenster
        .envs([("XDG_CURRENT_DESKTOP", "SuisseTux:KDE"), ("KDE_FULL_SESSION", "true"), ("KDE_SESSION_VERSION", "6"), ("KDE_HOME_READONLY", "1")]).current_dir("/").uid(NIEMAND).gid(NIEMAND).stdin(Stdio::null()).stdout(Stdio::null());
    let Ok(mut k) = k.spawn().map_err(|e| eprintln!("KWin {}: {e}", f.name)) else { return false };
    let bis = Instant::now() + Duration::from_secs(30);
    while Instant::now() < bis { match k.try_wait() { Ok(Some(s)) => return s.success(), Ok(None) => std::thread::sleep(Duration::from_millis(50)), Err(_) => break } }
    let _ = k.kill();
    let _ = k.wait();
    false
}
fn lage(g: Option<Grund>) -> Lage { match g { Some(Grund::Netzteil) => Lage::Akku, Some(Grund::KeinPlatz | Grund::StartbereichVoll) => Lage::KeinPlatz, Some(Grund::KeinNetz) => Lage::KeinNetz, _ => Lage::Fehler } }

async fn pruefen() -> Result<(), Box<dyn std::error::Error>> {
    if !kern::apt::installiert().contains_key(kwin::PAKET) { println!("Das abgeschlossene KWin ist nicht installiert"); return Ok(()) }
    let mut s = Stand::laden();
    for n in kwin::laufende() { s.gesehen.insert(n, treiber::jetzt()); }
    let c = Connection::system().await?;
    let halt = if !kwin::an() { Some(Lage::Unbekannt) } else if treiber::akku() { Some(Lage::Akku) } else if getaktet(&c).await { Some(Lage::Getaktet) } else { None };
    if let Some(l) = halt { s.lage = l; println!("Heute nichts: {l:?}"); return Ok(s.sichern()?) }
    // Vor dem Planen sichern: Der Dienst liest, welche Fassung noch benutzt wird
    s.sichern()?;
    // Eine neue Adresse gilt sofort, und nach einem Fehlschlag zählt nicht, dass die Listen von Debian frisch sind
    let alt = if quelle::uebernommen() && matches!(s.lage, Lage::Aktuell | Lage::Bereit) { Duration::from_secs(20 * 3600) } else { Duration::ZERO };
    let listen = listen(&c, alt).await;
    s.lage = match (quelle::adresse(), listen) {
        (None, _) => Lage::KeineQuelle,
        (_, None) => Lage::KeinNetz,
        (Some(a), Some(schlecht)) => if schlecht.iter().any(|q| Some(q.as_str()) == quelle::ort(&a)) { Lage::Quelle } else { Lage::Aktuell },
    };
    s.geprueft = treiber::jetzt();
    // Zuerst kommt das Neue, danach geht das Überflüssige
    for _ in 0..3 {
        let nichts: [&str; 0] = [];
        match geduldig::<Plan, _>(&c, "Planen", &(Art::Kwin.name(), &nichts[..])).await {
            Ok(p) if p.leer() => break,
            Ok(p) => {
                let neu = p.neu.iter().filter_map(|x| kwin::fassung(&x.name)).max();
                println!("{}", neu.as_ref().map_or_else(|| format!("Alte Fassungen gehen: {}", p.weg.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ")), |n| format!("Neue Fassung: {}", n.name)));
                if neu.is_some() { Stand { lage: Lage::Bereit, ..s.clone() }.sichern()? }
                let e = ausfuehren(&c, Art::Kwin, &[]).await;
                if !e.gut { println!("Nicht eingespielt: {:?} {}", e.grund, e.einzelheiten); s.lage = lage(e.grund); break }
                if let Some(n) = neu { s.neu = Some((n.name, treiber::jetzt())) }
            }
            Err(g) => { println!("Kein Plan: {g:?}"); s.lage = lage(Some(g)); break }
        }
    }
    let da = kwinwahl::installiert();
    s.gesehen.retain(|n, _| da.iter().any(|f| &f.name == n));
    // Auch nach einem Update von Debian kann eine Bibliothek nicht mehr passen: Das zeigt sich hier und nicht erst bei der Anmeldung
    if let Some(f) = da.first() && !laeuft_hier(f) { println!("KWin {} startet auf diesem System nicht", f.name); s.lage = Lage::Untauglich }
    println!("{:?}, installiert: {}", s.lage, da.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", "));
    Ok(s.sichern()?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("pruefen") if rustix::process::geteuid().is_root() => pruefen().await,
        // Nur ansehen: ändert nichts und braucht keine Rechte
        Some("zeigen") => { println!("Installiert: {:?}\nLäuft: {:?}\nQuelle: {:?}\nStand: {:#?}", kwinwahl::installiert().iter().map(|f| &f.name).collect::<Vec<_>>(), kwin::laufende(), quelle::adresse(), Stand::laden()); Ok(()) }
        _ => Err("suissetux-kwin pruefen (als root) | zeigen".into()),
    }
}
