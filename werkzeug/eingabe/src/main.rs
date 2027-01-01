// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Bedient die Messumgebung (werkzeug/gpu-probe) wie ein Mensch: Maus, Rad, Tasten, Bilder. KWin braucht dafür KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 – nie auf einem echten System setzen.
//! Aufruf: eingabe [maus X Y | fahrt X Y MS | klick | rechts | druck | los | rad SCHRITTE PAUSE_MS | taste CODE | warte MS | foto DATEI | zeit NAME PID | zeitende]…
use std::{collections::HashMap, io::Read, os::fd::OwnedFd, time::{Duration, Instant}};
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, globals::{GlobalListContents, registry_queue_init}, protocol::wl_registry::WlRegistry};
use wayland_protocols_plasma::fake_input::client::org_kde_kwin_fake_input::OrgKdeKwinFakeInput as Ein;
struct S;
impl Dispatch<WlRegistry, GlobalListContents> for S { fn event(_: &mut S, _: &WlRegistry, _: <WlRegistry as wayland_client::Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<S>) {} }
delegate_noop!(S: Ein);
fn schlaf(ms: u64) { std::thread::sleep(Duration::from_millis(ms)) }
fn foto(datei: &str) -> Result<(), Box<dyn std::error::Error>> {
    let r = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    r.block_on(async {
        let c = zbus::Connection::session().await?; let (lies, schreib) = std::io::pipe()?; let o: HashMap<&str, zbus::zvariant::Value> = HashMap::from([("include-cursor", false.into()), ("native-resolution", true.into())]);
        let leser = std::thread::spawn(move || { let mut v = vec![]; let mut l = lies; let _ = l.read_to_end(&mut v); v });
        let a = c.call_method(Some("org.kde.KWin"), "/org/kde/KWin/ScreenShot2", Some("org.kde.KWin.ScreenShot2"), "CaptureWorkspace", &(o, zbus::zvariant::Fd::from(OwnedFd::from(schreib)))).await?;
        let m: HashMap<String, zbus::zvariant::OwnedValue> = a.body().deserialize()?; let z = |k: &str| m.get(k).and_then(|v| u32::try_from(v).ok()).unwrap_or(0); let (b, h, zeile) = (z("width"), z("height"), z("stride") as usize); drop(a);
        let v = leser.join().unwrap(); let mut p = Vec::with_capacity((b * h * 3) as usize); for y in 0..h as usize { for q in v[y * zeile..y * zeile + b as usize * 4].chunks_exact(4) { p.extend([q[2], q[1], q[0]]) } }
        image::RgbImage::from_raw(b, h, p).ok_or("Bild")?.save(datei)?; Ok(())
    })
}
/// Rechenzeit des Hauptfadens und aller Fäden eines Prozesses in ms
fn cpu(pid: &str) -> (f64, f64) { let l = |p: String| std::fs::read_to_string(p).ok().and_then(|t| t.split(' ').next()?.parse::<f64>().ok()).unwrap_or(0.0) / 1e6; let alle = std::fs::read_dir(format!("/proc/{pid}/task")).into_iter().flatten().flatten().map(|t| l(format!("{}/schedstat", t.path().display()))).sum(); (l(format!("/proc/{pid}/task/{pid}/schedstat")), alle) }
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let c = Connection::connect_to_env()?; let (g, mut q) = registry_queue_init::<S>(&c)?; let e: Ein = g.bind(&q.handle(), 1..=5, ())?; e.authenticate("Messung".into(), "Messung".into());
    let mut a = std::env::args().skip(1); let mut ort = (0.0f64, 0.0f64); let mut lauf: Option<(String, String, Instant, (f64, f64))> = None;
    while let Some(b) = a.next() {
        let mut z = || a.next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
        match b.as_str() {
            "maus" => { ort = (z(), z()); e.pointer_motion_absolute(ort.0, ort.1) }
            "fahrt" => { let (x, y, ms) = (z(), z(), z()); let n = (ms / 2.0).max(1.0) as u32; for i in 1..=n { let t = i as f64 / n as f64; e.pointer_motion_absolute(ort.0 + (x - ort.0) * t, ort.1 + (y - ort.1) * t); c.flush()?; schlaf(2) } ort = (x, y) }
            "klick" => { e.button(0x110, 1); c.flush()?; schlaf(30); e.button(0x110, 0) } "rechts" => { e.button(0x111, 1); c.flush()?; schlaf(30); e.button(0x111, 0) }
            "druck" => e.button(0x110, 1), "los" => e.button(0x110, 0),
            "rad" => { let (n, p) = (z(), z()); for _ in 0..n.abs() as u32 { e.axis(0, 15.0 * n.signum()); c.flush()?; schlaf(p as u64) } }
            "taste" => { let k = z() as u32; e.keyboard_key(k, 1); c.flush()?; schlaf(20); e.keyboard_key(k, 0) }
            "warte" => { let ms = z(); q.roundtrip(&mut S)?; schlaf(ms as u64) }
            "foto" => { q.roundtrip(&mut S)?; let d = a.next().unwrap_or_default(); if let Err(f) = foto(&d) { eprintln!("Bild {d}: {f}") } }
            "zeit" => { let (n, p) = (a.next().unwrap_or_default(), a.next().unwrap_or_default()); let w = cpu(&p); lauf = Some((n, p, Instant::now(), w)) }
            "zeitende" => if let Some((n, p, t, w)) = lauf.take() { let j = cpu(&p); println!("{n}: {:.0} ms Dauer, Hauptfaden {:.1} ms, alle Fäden {:.1} ms", t.elapsed().as_secs_f64() * 1e3, j.0 - w.0, j.1 - w.1) },
            u => return Err(format!("unbekannt: {u}").into()),
        }
        c.flush()?;
    }
    q.roundtrip(&mut S)?; Ok(())
}
