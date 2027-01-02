// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Name des Geräts, Angaben zum PC, angeschlossene Geräte und das Starten anderer Programme
use super::*;
const HN: &str = "org.freedesktop.hostname1"; const HP: &str = "/org/freedesktop/hostname1";

pub async fn lesen() -> Result<System, Fehler> {
    let c = systembus().await?; let h = alle_werte(c, HN, HP, HN).await?; let s = |k: &str| wert::<String>(&h, k).unwrap_or_default();
    Ok(System { name: Some(s("PrettyHostname")).filter(|n| !n.is_empty()).unwrap_or_else(|| s("Hostname")), modell: modell(&s("HardwareVendor"), &s("HardwareModel")), updates: im_pfad("suisoftware") })
}
/// Platzhalter der Hersteller nicht zeigen, Hersteller nicht doppelt nennen
fn modell(h: &str, m: &str) -> String { let gut = |s: &str| !["", "System manufacturer", "System Product Name", "To Be Filled By O.E.M.", "Default string", "Not Specified"].iter().any(|x| x.eq_ignore_ascii_case(s.trim())); let kurz = h.split([',', ' ']).next().unwrap_or(""); match (gut(h), gut(m)) { (true, true) if !m.to_lowercase().starts_with(&kurz.to_lowercase()) => format!("{h} {m}"), (_, true) => m.into(), (true, false) => h.into(), _ => String::new() } }

/// Name im Netz: nur Kleinbuchstaben, Ziffern und `-`
pub fn netzname(n: &str) -> String {
    let mut aus = String::new(); for c in n.chars().flat_map(char::to_lowercase) { match c { 'ä' => aus.push_str("ae"), 'ö' => aus.push_str("oe"), 'ü' => aus.push_str("ue"), _ => for c in kern::suche::schlicht(&c.to_string()).chars() { if c.is_ascii_alphanumeric() { aus.push(c) } else if !aus.ends_with('-') && !aus.is_empty() { aus.push('-') } } } }
    aus.truncate(63); aus.trim_matches('-').into()
}
pub async fn name(n: &str) -> Result<(), Fehler> {
    let n = n.trim(); let fest = netzname(n); if fest.is_empty() { return Err("Name leer".into()) } let c = systembus().await?;
    bitten(c, HN, HP, HN, "SetStaticHostname", &(&fest, true)).await?; bitten(c, HN, HP, HN, "SetPrettyHostname", &(if n == fest { "" } else { n }, true)).await
}

pub async fn geraete() -> Geraete {
    // Alles zugleich: Die Seite erscheint so schnell wie die langsamste Antwort, nicht wie alle zusammen
    let (b, t, drucker, handys) = tokio::join!(bluetooth::lesen(), tastatur::lesen(), drucker::namen(), handy::namen()); let b = b.unwrap_or_default();
    Geraete { bluetooth: b.da.then_some(b.an), verbunden: b.geraete.iter().filter(|g| g.verbunden).map(|g| g.name.clone()).collect(), drucker, belegung: t.gewaehlt.iter().map(|b| b.name.clone()).collect::<Vec<_>>().join(", "), handys }
}
fn datei(p: &str) -> String { std::fs::read_to_string(p).unwrap_or_default() }
/// `Model name : AMD Ryzen 9 …` ohne Beiwerk
pub fn prozessor(t: &str) -> String { let n = t.lines().find_map(|z| z.strip_prefix("model name")).and_then(|z| z.split_once(':')).map(|z| z.1.trim()).unwrap_or(""); let n = n.split(" with ").next().unwrap_or(n).split(" @ ").next().unwrap_or(n); let mut n = n.replace("(R)", "").replace("(TM)", "").replace(" CPU", ""); if let Some(i) = n.find("-Core Processor") { n.truncate(n[..i].rfind(' ').unwrap_or(i)) } n.replace("  ", " ").replace(" Processor", "").trim().into() }
/// Zeilen von `lspci -mm`: Klasse, Hersteller, Gerät in Anführungszeichen. Aus „GB203 [GeForce RTX 5080]“ wird der Name in Klammern
pub fn grafik(t: &str) -> Vec<String> {
    t.lines().filter_map(|z| { let mut w = z.split('"').skip(1).step_by(2); let k = w.next()?; if !(k.contains("VGA") || k.contains("3D") || k.contains("Display")) { return None } let h = w.next()?; let g = w.next()?;
        let g = g.rfind('[').map_or(g, |i| g[i + 1..].trim_end_matches(']')); let h = if h.contains("NVIDIA") { "NVIDIA" } else if h.contains("AMD") || h.contains("Advanced Micro") { "AMD" } else if h.contains("Intel") { "Intel" } else { h.split([',', ' ']).next().unwrap_or("") }; Some(if g.starts_with(h) { g.to_string() } else { format!("{h} {g}") }) }).collect()
}
pub async fn info() -> Info {
    let os = datei("/etc/os-release"); let o = |k: &str| os.lines().find_map(|z| z.strip_prefix(k).and_then(|z| z.strip_prefix('='))).map(|w| w.trim_matches('"').to_string()).unwrap_or_default();
    let h = match systembus().await { Ok(c) => alle_werte(c, HN, HP, HN).await.unwrap_or_default(), Err(_) => Werte::new() }; let s = |k: &str| wert::<String>(&h, k).unwrap_or_default(); let ram = datei("/proc/meminfo").lines().find_map(|z| z.strip_prefix("MemTotal:")).and_then(|z| z.split_whitespace().next()?.parse::<f64>().ok()).unwrap_or(0.0) / 1048576.0;
    let platz = rustix::fs::statvfs("/").map(|v| (v.f_blocks.saturating_sub(v.f_bavail) * v.f_frsize, v.f_blocks * v.f_frsize)).unwrap_or_default();
    // Belegter Speicher fehlt dem Kernel: auf die üblichen Baugrössen aufrunden
    let ram = [4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384, 512].into_iter().find(|g| *g as f64 >= ram && ram > *g as f64 * 0.88).map(|g| format!("{g} {}", crate::t("GB"))).unwrap_or_else(|| format!("{} {}", crate::netzseite::zahl(ram), crate::t("GB")));
    let zeilen = vec![("System", [o("PRETTY_NAME"), o("VERSION")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ")), ("Gerät", modell(&s("HardwareVendor"), &s("HardwareModel"))), ("Prozessor", prozessor(&datei("/proc/cpuinfo"))), ("Grafik", grafik(&laufen(&["lspci", "-mm"]).await.unwrap_or_default()).join(", ")), ("Arbeitsspeicher", ram), ("Kernel", s("KernelRelease")), ("Firmware", s("FirmwareVersion"))];
    Info { zeilen: zeilen.into_iter().filter(|z| !z.1.is_empty()).collect(), platz, mehr: im_pfad("suisysteminfo") }
}

/// Startet ein Programm als eigene Einheit: Es bleibt offen, wenn die Einstellungen schliessen
pub async fn starten(id: &str, befehl: &[&str]) -> Result<(), Fehler> { einreihen(id, befehl).await.map(|_| ()) }
/// Startet und sieht nach, ob das Programm auch offen bleibt. `false`: Es ging gleich wieder zu
pub async fn starten_und_nachsehen(id: &str, befehl: &[&str]) -> Result<bool, Fehler> {
    let n = einreihen(id, befehl).await?; tokio::time::sleep(Duration::from_millis(1500)).await;
    // Beendete Einheiten räumt systemd weg (`CollectMode`)
    Ok(sitzung().await?.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "GetUnit", &(n,)).await.is_ok())
}
async fn einreihen(id: &str, befehl: &[&str]) -> Result<String, Fehler> {
    let prog = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|o| o.join(befehl[0])).find(|p| p.is_file()).ok_or("Programm fehlt")?.to_string_lossy().into_owned(); let heim = kern::heim_ordner().to_string_lossy().into_owned();
    let name = format!("app-{}@{:x}.service", id.replace('-', "\\x2d"), chrono::Utc::now().timestamp_micros()); let e: Vec<(&str, Value)> = vec![("Description", id.into()), ("Type", "exec".into()), ("ExitType", "cgroup".into()), ("CollectMode", "inactive-or-failed".into()), ("Slice", "app.slice".into()), ("WorkingDirectory", heim.as_str().into()), ("ExecStart", Value::from(vec![(prog.as_str(), befehl.to_vec(), false)]))];
    sitzung().await?.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "StartTransientUnit", &(name.as_str(), "fail", e, Vec::<(String, Vec<(String, Value)>)>::new())).await?; Ok(name)
}
/// Gleicher Weg wie „Abmelden“ in der Schale
pub async fn abmelden() -> Result<(), Fehler> { zeit::vor_dem_abmelden().await; sitzung().await?.call_method(Some("org.freedesktop.systemd1"), "/org/freedesktop/systemd1", Some("org.freedesktop.systemd1.Manager"), "StopUnit", &("suissetux-sitzung.target", "replace")).await?; Ok(()) }
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn namen() { assert_eq!(netzname("Büro PC (oben)"), "buero-pc-oben"); assert_eq!(netzname("  --  "), ""); assert_eq!(netzname("Éclair"), "eclair"); assert_eq!(netzname(&"a".repeat(99)).len(), 63) }
    #[test] fn hardware() {
        assert_eq!(prozessor("processor : 0\nmodel name\t: AMD Ryzen 9 9900X3D 12-Core Processor\n"), "AMD Ryzen 9 9900X3D"); assert_eq!(prozessor("model name : Intel(R) Core(TM) i7-1165G7 CPU @ 2.80GHz"), "Intel Core i7-1165G7");
        assert_eq!(grafik("00:01.0 \"VGA compatible controller\" \"NVIDIA Corporation\" \"GB203 [GeForce RTX 5080]\" -ra1 \"x\" \"y\"\n00:02.0 \"Ethernet controller\" \"a\" \"b\""), ["NVIDIA GeForce RTX 5080"]);
        assert_eq!(modell("LENOVO", "ThinkPad X1"), "LENOVO ThinkPad X1"); assert_eq!(modell("ASUS", "System Product Name"), "ASUS"); assert_eq!(modell("HP", "HP ProBook"), "HP ProBook"); assert_eq!(modell("Default string", "Default string"), "");
    }
}
