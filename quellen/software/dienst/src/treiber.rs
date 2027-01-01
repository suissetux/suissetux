// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! `suissetux-treiber`: hält den NVIDIA-Treiber aktuell. Zweimal täglich vom Zeitgeber gestartet, nur bei eingebauter NVIDIA-Karte.
//! Entscheidet hier, ob es passt (Strom, Netz, Kernelmodul); installiert wird im Dienst von Sui-Software, damit nie zwei Vorgänge zugleich laufen.
//! `suissetux-treiber melden` läuft als Benutzer und zeigt, dass ein neuer Treiber auf den Neustart wartet.
mod bote;
use bote::{ausfuehren, geduldig, getaktet, listen};
use kern::{auftrag::{Art, Grund, Plan}, flatpak, sprache::{t, tf}, treiber::{self, Lage, Stand, Umfeld}};
use std::{collections::HashMap, time::Duration};
use zbus::{Connection, Variant};

/// Flatpak-Apps brauchen eine Grafik-Laufzeit in genau der Fassung des Treibers, der nach dem nächsten Start läuft
fn laufzeit(version: &str) {
    let Some(n) = flatpak::nvidia_fehlt(Some(version), &flatpak::installiert()) else { return };
    let o = kern::apt::befehl("flatpak").args(["install", "--system", "--noninteractive", "-y", "flathub", &n]).output();
    eprintln!("Grafik-Laufzeit {n}: {}", o.map_or_else(|e| e.to_string(), |o| if o.status.success() { "eingerichtet".into() } else { kern::text::zeile(&String::from_utf8_lossy(&o.stderr), 300) }));
}

/// Karte erst später eingebaut: Videobeschleunigung für Browser nachholen, wie im Installer. Eigener Schritt aus der eigenen Quelle, damit im Treiberschritt
/// weiter nur Pakete von NVIDIA und Debian stehen. Auch das macht der Dienst von Sui-Software: Hier ist /usr nur lesbar, apt bliebe mit halb installierten Paketen stehen.
async fn video(c: &Connection, s: &mut Stand) {
    const P: &str = "suissetux-video";
    if s.video { return }
    let da = || kern::apt::befehl("dpkg-query").args(["-W", "-f", "${db:Status-Status}", P]).output().is_ok_and(|o| o.stdout == b"installed");
    if !da() { let e = ausfuehren(c, Art::Installieren, &[P]).await; eprintln!("Videobeschleunigung: {}", if e.gut { "eingerichtet".into() } else { format!("{:?} {}", e.grund, kern::text::zeile(&e.einzelheiten, 300)) }) }
    s.video = da();
}

async fn pruefen() -> Result<(), Box<dyn std::error::Error>> {
    if treiber::karten().is_empty() { println!("Keine NVIDIA-Grafikkarte"); return Ok(()) }
    let mut s = Stand::laden();
    let version = |u: &Umfeld| u.installiert().map(kern::version::kurz).unwrap_or_default();
    let c = Connection::system().await?;
    let halt = if !treiber::an() { println!("Vom Benutzer ausgeschaltet"); Some(Lage::Unbekannt) } else if treiber::akku() { Some(Lage::Akku) } else if getaktet(&c).await { Some(Lage::Getaktet) } else { None };
    if let Some(l) = halt { (s.lage, s.version) = (l, version(&Umfeld::lesen())); println!("Heute nichts: {l:?}"); return Ok(s.sichern()?) }
    listen(&c, Duration::from_secs(20 * 3600)).await;
    let u = Umfeld::lesen();
    let ziel = u.ziel(&s.gescheitert); let wartet = (u.installiert().is_some() && s.gescheitert == u.merkmal()).then(|| treiber::serie(&u.neu)).flatten();
    (s.version, s.wartet, s.geprueft) = (version(&u), wartet, treiber::jetzt());
    if let Some(w) = wartet { println!("Serie {w} gibt es, sie liess sich für diesen Kernel aber nicht bauen") }
    let Some(z) = ziel else { s.lage = if u.installiert().is_none() { Lage::Frei } else if wartet.is_some() { Lage::Wartet } else { Lage::Aktuell }; return Ok(s.sichern()?) };
    let nichts: [&str; 0] = [];
    let plan = geduldig::<Plan, _>(&c, "Planen", &(Art::Treiber.name(), &nichts[..])).await;
    match plan {
        Ok(p) if p.leer() => s.lage = if treiber::geladen().is_some_and(|g| g != s.version) { Lage::Eingespielt } else if wartet.is_some() { Lage::Wartet } else { Lage::Aktuell },
        Ok(_) => {
            println!("Neuer Treiber: {} → {}", if s.version.is_empty() { "keiner" } else { &s.version }, z.version);
            s.lage = Lage::Bereit;
            s.sichern()?;
            let e = ausfuehren(&c, Art::Treiber, &[]).await;
            // Der Dienst hat den neuen Stand geschrieben
            s = Stand { geprueft: treiber::jetzt(), ..Stand::laden() };
            if !e.gut { println!("Nicht eingespielt: {:?} {}", e.grund, e.einzelheiten); s.lage = lage(e.grund) }
        }
        Err(g) => { println!("Kein Plan: {g:?}"); s.lage = lage(Some(g)) }
    }
    if !s.version.is_empty() { laufzeit(&s.version); video(&c, &mut s).await }
    println!("{:?}, {}", s.lage, s.version);
    Ok(s.sichern()?)
}
fn lage(g: Option<Grund>) -> Lage { match g { Some(Grund::Netzteil) => Lage::Akku, Some(Grund::KeinPlatz | Grund::StartbereichVoll) => Lage::KeinPlatz, Some(Grund::KeinNetz) => Lage::KeinNetz, _ => Lage::Fehler } }

/// Einmal je neuem Treiber und nur, solange er wirklich auf den Neustart wartet
async fn melden() -> Result<(), Box<dyn std::error::Error>> {
    let Some((_, neu, wann)) = Stand::laden().neu else { return Ok(()) };
    if treiber::geladen().is_some_and(|g| g == neu) { return Ok(()) }
    let ordner = std::env::var_os("XDG_STATE_HOME").map(std::path::PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(std::path::PathBuf::from(std::env::var_os("HOME")?).join(".local/state"))).ok_or("HOME fehlt")?.join("suissetux");
    let merker = ordner.join("treiber-gemeldet");
    if std::fs::read_to_string(&merker).is_ok_and(|m| m.trim() == wann.to_string()) { return Ok(()) }
    let c = Connection::session().await?;
    let text = tf("NVIDIA {} ist eingespielt und nach dem Neustart aktiv. Starten Sie bald neu: Bis dahin öffnen sich manche Spiele und 3D-Programme nicht.", &neu);
    let nichts: Vec<&str> = Vec::new();
    c.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &("Sui-Software", 0u32, "suisoftware", t("Neuer Grafiktreiber"), text.as_str(), nichts, HashMap::from([("desktop-entry", Variant::from("suisoftware"))]), 0i32)).await?;
    std::fs::create_dir_all(&ordner)?;
    Ok(std::fs::write(merker, wann.to_string())?)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some("pruefen") if rustix::process::geteuid().is_root() => pruefen().await,
        Some("melden") => melden().await,
        // Nur ansehen: ändert nichts und braucht keine Rechte
        Some("zeigen") => { let u = Umfeld::lesen(); println!("Karten: {}\nInstalliert: {:?}\nZiel: {:#?}", u.karten.join(" "), u.installiert(), u.ziel("")); Ok(()) }
        _ => Err("suissetux-treiber pruefen (als root) | melden | zeigen".into()),
    }
}
