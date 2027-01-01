// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! suissetux-bildausgabe: führt Protokoll über die Bildausgabe (Karten, Bildschirme, Triple Buffering, Fehler).
//!
//! Triple Buffering entscheidet KWin selbst: KWin 6.6 lässt es bei NVIDIA aus und benutzt es bei AMD und Intel. Bis zur sechsten ISO schaltete
//! dieses Programm es bei NVIDIA ein; seit dem 29.12.2026 gilt wieder die Vorgabe von KWin. Freigegeben für NVIDIA ist
//! es erst ab KWin 6.7. Den Schalter der zehnten ISO gibt es nicht mehr (mit diesem KWin fehlerhaft).
//! Wer ihn benutzt hat, dem räumt `anmelden` die Datei von damals weg; ab der nächsten Anmeldung gilt wieder die Vorgabe.
//!
//!   anmelden      nach dem Start von KWin: hält fest, was gilt
//!   nachtragen    stündlich und beim Abmelden: Fehler der Bildausgabe seit dem letzten Mal
//!
//! Protokoll: ~/.local/state/suissetux/bildausgabe.log. Das Programm hält die Anmeldung nie auf und endet immer mit Erfolg.
// SPDX-License-Identifier: GPL-3.0-or-later
use std::{collections::BTreeMap, env, fs, io::Write, path::{Path, PathBuf}, process::{Command, Stdio}};

const SCHALTER: &str = "KWIN_DRM_DISABLE_TRIPLE_BUFFERING";
const GRENZE: u64 = 1 << 20;

#[derive(Clone, Debug, Default, PartialEq)]
struct Karte { name: String, treiber: String, kennung: String, innen: usize, bildschirme: Vec<String> }
fn text(p: PathBuf) -> String { fs::read_to_string(p).unwrap_or_default().trim().to_string() }
/// Grafikkarten mit ihren angeschlossenen Bildschirmen aus /sys/class/drm
fn karten(drm: &Path) -> Vec<Karte> {
    let namen: Vec<String> = fs::read_dir(drm).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let mut v: Vec<Karte> = namen.iter().filter(|n| n.strip_prefix("card").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))).map(|n| {
        let g = drm.join(n).join("device"); let treiber = fs::read_link(g.join("driver")).ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
        let mut bildschirme: Vec<String> = namen.iter().filter_map(|a| a.strip_prefix(&format!("{n}-"))).filter(|a| text(drm.join(format!("{n}-{a}")).join("status")) == "connected" && !a.starts_with("Writeback")).map(String::from).collect(); bildschirme.sort();
        let innen = bildschirme.iter().filter(|b| ["eDP", "LVDS", "DSI"].iter().any(|i| b.starts_with(i))).count();
        Karte { name: n.clone(), treiber, kennung: format!("{}:{}", text(g.join("vendor")), text(g.join("device"))).replace("0x", ""), innen, bildschirme }
    }).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name)); v
}
/// Auf welcher Karte KWin rechnet: zuerst zählen eingebaute Bildschirme, dann alle (drm_backend.cpp, initialize). Bei Gleichstand ist es nicht vorhersehbar
fn rechnet(k: &[Karte]) -> Option<&Karte> {
    let rang = |k: &Karte| (k.innen, k.bildschirme.len()); let beste = k.iter().max_by_key(|k| rang(k))?;
    (k.iter().filter(|x| rang(x) == rang(beste)).count() == 1).then_some(beste)
}
/// Meldungen, die auf ein Problem der Bildausgabe hinweisen, nach Art gezählt
const KWIN: &[(&str, &str)] = &[("Pageflip timed out", "Bildwechsel blieb aus"), ("Pageflip arrived after all", "Bildwechsel kam verspätet"), ("commit failed", "Bild wurde abgelehnt"), ("main thread was hanging", "KWin stand kurz still"), ("Primary gpu has been removed", "Grafikkarte verschwunden"), ("Falling back to legacy mode", "alter Anzeigemodus"), ("Creating a swapchain for", "Fläche von KWin liess sich nicht zeichnen"), ("Failed to allocate a swapchain buffer", "Bildpuffer fehlte"), ("Failed to allocate an egl gbm swapchain", "Bildpuffer fehlte"), ("Failed to allocate an offscreen texture", "Speicher der Grafikkarte knapp")];
const KERNEL: &[(&str, &str)] = &[("NVRM: Xid", "Fehler der NVIDIA-Karte (Xid)"), ("nvidia-modeset: ERROR", "NVIDIA-Anzeige: Fehler"), ("nvidia-modeset: WARNING", "NVIDIA-Anzeige: Warnung"), ("[nvidia-drm]", "NVIDIA-DRM-Meldung"), ("lip event timeout", "Bildwechsel blieb aus (Kernel)"), ("fallen off the bus", "Karte nicht mehr erreichbar"), ("GPU reset", "Karte wurde zurückgesetzt")];
/// Gehört zum normalen Betrieb oder hat nichts mit dem Bild zu tun: wird festgehalten, ist aber kein Fehler
const HINWEISE: &[(&str, &str)] = &[("Infoframe changed on CRTC", "HDR oder Farbraum umgeschaltet (normal)"), ("Unpatched return thunk", "Kernelwarnung: Ein Modul nutzt nicht jeden Schutz gegen Lücken im Prozessor. Betrifft weder Bild noch Tempo"), ("Loading NVIDIA UNIX", "NVIDIA-Modul geladen (normal)"),
    // KWin 6.8, src/plugins/qpa/window.cpp: Für eigene kleine Fenster versucht es ein Bildformat nach dem anderen
    ("allocate a graphics buffer for a swapchain", "KWin nahm für ein eigenes Fenster das nächste Bildformat (normal)"),
    // KWin 6.8, src/plugins/blur/blur.cpp: Unter acht Punkten Breite oder Höhe lässt sich nichts weichzeichnen, etwa während eine Karte aufgeht. Dieses eine Bild kommt ohne Glas
    ("Failed to create an offscreen framebuffer", "Glasfläche für ein Bild zu klein zum Weichzeichnen (normal)")];
fn zaehlen(zeilen: &str, arten: &[(&'static str, &'static str)]) -> BTreeMap<&'static str, (usize, Vec<String>)> {
    let mut m: BTreeMap<&str, (usize, Vec<String>)> = BTreeMap::new();
    for z in zeilen.lines() {
        // „Loading driver“ und „Initialized“ gehören zu jedem Start
        if z.contains("Loading driver") || z.contains("Initialized") || arten != HINWEISE && HINWEISE.iter().any(|(w, _)| z.contains(w)) { continue }
        if let Some((_, n)) = arten.iter().find(|(w, _)| z.contains(w)) { let e = m.entry(n).or_default(); e.0 += 1; if e.1.len() < 3 { e.1.push(z.chars().take(300).collect()) } }
    } m
}

fn aus(befehl: &str, werte: &[&str]) -> String { Command::new(befehl).args(werte).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default() }
fn ablage() -> Option<PathBuf> { let o = env::var_os("XDG_STATE_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".local/state")))?.join("suissetux"); fs::create_dir_all(&o).ok()?; Some(o) }
fn schreiben(t: &str) {
    let Some(o) = ablage() else { return }; let p = o.join("bildausgabe.log");
    if fs::metadata(&p).is_ok_and(|m| m.len() > GRENZE) { let _ = fs::rename(&p, o.join("bildausgabe.1.log")); }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(p) { let _ = f.write_all(t.as_bytes()); }
}
/// Der Wert, mit dem KWin wirklich läuft. kwin_wayland selbst ist geschützt (Sonderrecht), sein Elternprogramm hat dieselbe Umgebung
fn in_kwin() -> Option<String> {
    let pid = fs::read_dir("/proc").ok()?.flatten().find(|e| text(e.path().join("comm")) == "kwin_wayland_wr" && fs::read(e.path().join("environ")).is_ok())?;
    let u = fs::read(pid.path().join("environ")).ok()?; let z = u.split(|b| *b == 0).filter_map(|z| std::str::from_utf8(z).ok()).find_map(|z| z.strip_prefix(SCHALTER)?.strip_prefix('=')); Some(z.unwrap_or("").to_string())
}
/// Bildschirme mit Auflösung, Bildrate, VRR und HDR
fn anzeigen(json: &str) -> Vec<String> {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(json) else { return vec![] };
    j["outputs"].as_array().into_iter().flatten().filter(|o| o["enabled"] != false).map(|o| {
        let m = o["modes"].as_array().and_then(|m| m.iter().find(|m| m["id"] == o["currentModeId"])); let z = |v: &serde_json::Value| v.as_f64().unwrap_or(0.0);
        format!("{}: {}, Skalierung {}, VRR {}, HDR {}", o["name"].as_str().unwrap_or("?"), m.map_or("?".into(), |m| format!("{}x{} mit {:.2} Hz", z(&m["size"]["width"]), z(&m["size"]["height"]), z(&m["refreshRate"]))), z(&o["scale"]), match o["vrrPolicy"].as_u64() { Some(0) => "aus", Some(1) => "immer", Some(2) => "automatisch", _ => "nicht möglich" }, if o["hdr"] == true { "ein" } else { "aus" })
    }).collect()
}
fn triple(gilt: Option<&str>, nvidia: bool) -> String {
    match gilt {
        Some("") => format!("Triple Buffering: {} (Vorgabe von KWin)\n", if nvidia { "bei NVIDIA AUS, bei anderen Karten EIN" } else { "EIN" }),
        Some("0") => format!("Triple Buffering: EIN ({SCHALTER}=0, vom Benutzer gesetzt)\n"), Some("1") => format!("Triple Buffering: AUS ({SCHALTER}=1, vom Benutzer gesetzt)\n"),
        Some(w) => format!("Triple Buffering: unklarer Wert „{w}“ in {SCHALTER}\n"), None => "Triple Buffering: KWin nicht gefunden\n".into(),
    }
}
/// Was der Schalter der zehnten ISO hinterliess. Eigene Dateien des Benutzers in environment.d bleiben
fn altlast(konfig: &Path, stand: &Path) -> bool {
    for n in ["triple-buffering.probe", "triple-buffering.aus"] { let _ = fs::remove_file(stand.join(n)); }
    let p = konfig.join("environment.d/zz-suissetux-triple-buffering.conf"); fs::read_to_string(&p).is_ok_and(|t| t.starts_with("# Geschrieben von den Einstellungen")) && fs::remove_file(p).is_ok()
}
/// Welches KWin läuft: das abgeschlossene unter /opt oder das von Debian
fn kwin() -> String { env::var("SUISSETUX_KWIN").ok().and_then(|p| Some(format!("{} (eigene Fassung)", p.strip_prefix(&format!("{}/", kwinwahl::ORT))?))).unwrap_or_else(|| format!("{} (Debian)", aus("dpkg-query", &["-W", "-f=${Version}", "kwin-wayland"]))) }
fn anmelden() {
    let konfig = env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).or_else(|| env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    if let (Some(k), Some(s)) = (konfig, ablage()) && altlast(&k, &s) { schreiben("Triple Buffering: alten Schalter entfernt, ab der nächsten Anmeldung gilt die Vorgabe von KWin\n") }
    // Die Bildschirme sind einen Augenblick nach dem Start von KWin eingerichtet
    std::thread::sleep(std::time::Duration::from_secs(8)); nachtragen();
    let k = karten(Path::new("/sys/class/drm")); let mut t = format!("\n=== {} Anmeldung\n", aus("date", &["+%F %T"]));
    t += &format!("KWin {}, Kernel {}, NVIDIA-Treiber {}\n", kwin(), text("/proc/sys/kernel/osrelease".into()), Some(text("/sys/module/nvidia/version".into())).filter(|v| !v.is_empty()).unwrap_or("keiner".into()));
    for k in &k { t += &format!("Karte {}: {} ({}), Bildschirme: {}\n", k.name, k.treiber, k.kennung, if k.bildschirme.is_empty() { "keine".into() } else { k.bildschirme.join(", ") }) }
    t += &format!("KWin rechnet auf: {}\n", rechnet(&k).map_or("nicht sicher bekannt".into(), |r| format!("{} ({})", r.name, r.treiber)));
    t += &triple(in_kwin().as_deref(), env::var_os("SUISSETUX_KWIN").is_none() && k.iter().any(|k| k.treiber == "nvidia")); // ab 6.7 auch dort eingeschaltet
    for a in anzeigen(&aus("timeout", &["10", &kwinwahl::kscreen_doctor(env::var_os("SUISSETUX_KWIN")), "-j"])) { t += &format!("Bildschirm {a}\n") }
    schreiben(&t);
}
fn nachtragen() {
    let Some(o) = ablage() else { return }; let marke = o.join("bildausgabe.zeit"); let jetzt = aus("date", &["+%s"]);
    let seit = Some(text(marke.clone())).filter(|z| !z.is_empty() && z.bytes().all(|b| b.is_ascii_digit())).unwrap_or_else(|| "0".into());
    // Auch, was die letzte Sitzung vor einem Absturz noch schrieb. Beim ersten Mal nur der laufende Start
    let bereich = if seit == "0" { vec!["-b".to_string()] } else { vec!["--since".into(), format!("@{seit}")] };
    let lesen = |f: &str| { let mut w = vec!["-q", "--no-pager", "-o", "short-iso", f]; w.extend(bereich.iter().map(String::as_str)); aus("journalctl", &w) };
    let (kern, kwin) = (lesen("_TRANSPORT=kernel"), lesen("--user-unit=plasma-kwin_wayland.service")); let mut m = zaehlen(&kwin, KWIN); m.extend(zaehlen(&kern, KERNEL));
    let _ = fs::write(marke, &jetzt); let zeit = aus("date", &["+%F %T"]);
    schreiben(&bericht(&zeit, m, zaehlen(&format!("{kern}\n{kwin}"), HINWEISE)));
}
fn bericht(zeit: &str, fehler: BTreeMap<&str, (usize, Vec<String>)>, hinweise: BTreeMap<&str, (usize, Vec<String>)>) -> String {
    let mut t = format!("{zeit} Bildausgabe: {}\n", if fehler.is_empty() { "keine Fehler" } else { "FEHLER" });
    for (n, (z, b)) in fehler { t += &format!("  {z} mal: {n}\n"); for b in b { t += &format!("      {b}\n") } } for (n, (z, _)) in hinweise { t += &format!("  Hinweis, {z} mal: {n}\n") } t
}
fn main() {
    match env::args().nth(1).as_deref() { Some("anmelden") => anmelden(), Some("nachtragen") => nachtragen(), _ => eprintln!("suissetux-bildausgabe anmelden | nachtragen") }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn k(n: &str, t: &str, b: &[&str]) -> Karte { Karte { name: n.into(), treiber: t.into(), innen: b.iter().filter(|b| b.starts_with("eDP")).count(), bildschirme: b.iter().map(|b| b.to_string()).collect(), ..Default::default() } }
    #[test] fn rechnende_karte() {
        let r = |k: &[Karte]| rechnet(k).map(|k| k.treiber.clone());
        // RTX mit Bildschirm neben der Grafikeinheit des Ryzen; Laptop mit eingebautem Bildschirm an der anderen Karte; Gleichstand
        assert_eq!(r(&[k("card0", "amdgpu", &[]), k("card1", "nvidia", &["DP-1"])]).as_deref(), Some("nvidia")); assert_eq!(r(&[k("card0", "i915", &["eDP-1"]), k("card1", "nvidia", &["DP-1", "DP-2"])]).as_deref(), Some("i915"));
        assert_eq!(r(&[k("card0", "amdgpu", &["HDMI-A-1"]), k("card1", "nvidia", &["DP-1"])]), None); assert_eq!(r(&[]), None);
    }
    #[test] fn triple_in_worten() {
        assert_eq!(triple(Some(""), true), "Triple Buffering: bei NVIDIA AUS, bei anderen Karten EIN (Vorgabe von KWin)\n"); assert_eq!(triple(Some(""), false), "Triple Buffering: EIN (Vorgabe von KWin)\n");
        assert!(triple(Some("0"), true).contains("EIN") && triple(Some("1"), true).contains("AUS") && triple(Some("x"), true).contains("unklar") && triple(None, true).contains("nicht gefunden"));
    }
    #[test] fn alter_schalter_weg() {
        let o = env::temp_dir().join(format!("bildausgabe-alt-{}", std::process::id())); let _ = fs::remove_dir_all(&o); let e = o.join("environment.d"); fs::create_dir_all(&e).unwrap(); let p = e.join("zz-suissetux-triple-buffering.conf");
        fs::write(&p, "# Geschrieben von den Einstellungen, Seite „Bildschirm“.\nX=0\n").unwrap(); fs::write(e.join("kwin.conf"), "X=1\n").unwrap(); fs::write(o.join("triple-buffering.aus"), "\n").unwrap();
        assert!(altlast(&o, &o) && !p.exists() && e.join("kwin.conf").exists() && !o.join("triple-buffering.aus").exists() && !altlast(&o, &o)); fs::write(&p, "X=0\n").unwrap(); assert!(!altlast(&o, &o) && p.exists(), "selbst geschrieben bleibt"); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn aus_sys() {
        let o = env::temp_dir().join(format!("bildausgabe-{}", std::process::id())); let _ = fs::remove_dir_all(&o);
        for (d, s) in [("card0", ""), ("card1", ""), ("card1-DP-1", "connected"), ("card1-HDMI-A-1", "disconnected"), ("card0-Writeback-1", "connected"), ("renderD128", "")] { fs::create_dir_all(o.join(d)).unwrap(); if !s.is_empty() { fs::write(o.join(d).join("status"), format!("{s}\n")).unwrap() } }
        for (c, t, v) in [("card0", "amdgpu", "0x1002"), ("card1", "nvidia", "0x10de")] { fs::create_dir_all(o.join(c).join("device")).unwrap(); fs::write(o.join(c).join("device/vendor"), v).unwrap(); fs::write(o.join(c).join("device/device"), "0x2b85").unwrap(); std::os::unix::fs::symlink(format!("/drivers/{t}"), o.join(c).join("device/driver")).unwrap() }
        let v = karten(&o); assert_eq!((v.len(), v[0].bildschirme.len()), (2, 0)); assert_eq!((v[1].treiber.as_str(), v[1].kennung.as_str(), v[1].bildschirme.clone()), ("nvidia", "10de:2b85", vec!["DP-1".to_string()]));
        assert_eq!(rechnet(&v).map(|k| k.name.as_str()), Some("card1")); fs::remove_dir_all(o).unwrap();
    }
    #[test] fn meldungen() {
        let m = zaehlen("a kwin: Pageflip timed out! This is a bug\nb gut\nc kwin: atomic commit failed: Invalid\nd kwin: Pageflip timed out!", KWIN); assert_eq!((m["Bildwechsel blieb aus"].0, m["Bild wurde abgelehnt"].0, m.len()), (2, 1, 2));
        let n = zaehlen("x [drm] [nvidia-drm] [GPU ID 0x00000100] Loading driver\ny NVRM: Xid (PCI:0000:01:00): 109, pid=1", KERNEL); assert_eq!((n.len(), n["Fehler der NVIDIA-Karte (Xid)"].0), (1, 1));
        // Aus dem ersten Lauf auf echter Hardware: jede Umschaltung auf HDR schrieb fünf angebliche Fehler
        let hdr = "x kernel: [drm] [nvidia-drm] Infoframe changed on CRTC 0 (hdr=1 colorspace=1 vsif=0), adding planes on CRTC to atomic commit\ny kernel: Unpatched return thunk in use. This should not happen!"; assert!(zaehlen(hdr, KERNEL).is_empty());
        let h = zaehlen(hdr, HINWEISE); assert_eq!(h.len(), 2); let b = bericht("Z", BTreeMap::new(), h); assert!(b.starts_with("Z Bildausgabe: keine Fehler\n  Hinweis, 1 mal: ") && b.lines().count() == 3, "{b}"); assert!(bericht("Z", n, BTreeMap::new()).contains("Bildausgabe: FEHLER\n  1 mal: Fehler der NVIDIA-Karte"));
        let k = "x kwin_wayland[1]: Failed to allocate a graphics buffer for a swapchain\nx kwin_wayland[1]: Invalid framebuffer status:  \"GL_FRAMEBUFFER_INCOMPLETE_ATTACHMENT\"\nx kwin_wayland[1]: Failed to create an offscreen framebuffer\nx kwin_wayland[1]: Creating a swapchain for OffscreenQuickView failed!"; assert_eq!((zaehlen(k, KWIN).len(), zaehlen(k, HINWEISE).len()), (1, 2));
    }
    #[test] fn bildschirme() {
        let a = anzeigen(r#"{"outputs":[{"name":"DP-1","enabled":true,"currentModeId":"3","scale":2,"vrrPolicy":0,"hdr":true,"modes":[{"id":"3","refreshRate":144.0,"size":{"width":3840,"height":2160}}]},{"name":"X","enabled":false}]}"#);
        assert_eq!(a, ["DP-1: 3840x2160 mit 144.00 Hz, Skalierung 2, VRR aus, HDR ein"]); assert!(anzeigen("kaputt").is_empty());
    }
}
