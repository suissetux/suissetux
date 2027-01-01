// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Meldet Änderungen an Dateien über den Kern (inotify), statt immer wieder nachzusehen
use rustix::{event::{PollFd, PollFlags, Timespec, poll}, fs::inotify};
use std::{mem::MaybeUninit, path::PathBuf};
use tokio::sync::mpsc;
/// Beobachtet Dateien in ihren Ordnern: So gilt es auch, wenn eine Datei ersetzt wird oder noch fehlt. `None`, wenn der Kern es nicht zulässt.
/// Fehlt ein Ordner noch, wird sein Elternordner beobachtet, bis es ihn gibt.
pub fn dateien(dateien: Vec<PathBuf>) -> Option<mpsc::Receiver<()>> {
    use inotify::WatchFlags as W; let fd = inotify::init(inotify::CreateFlags::CLOEXEC).ok()?; let (tx, rx) = mpsc::channel(1);
    let anmelden = move |fd: &rustix::fd::OwnedFd| -> Vec<(i32, std::ffi::OsString, bool)> { dateien.iter().filter_map(|d| {
        let (o, n) = (d.parent()?, d.file_name()?.to_owned()); if let Ok(w) = inotify::add_watch(fd, o, W::CLOSE_WRITE | W::MOVED_TO | W::DELETE | W::DELETE_SELF | W::CREATE | W::MASK_ADD) { return Some((w, n, false)) }
        Some((inotify::add_watch(fd, o.parent()?, W::CREATE | W::MOVED_TO | W::MASK_ADD).ok()?, o.file_name()?.to_owned(), true)) }).collect() };
    let mut wer = anmelden(&fd); if wer.is_empty() { return None }
    std::thread::Builder::new().name("dateien".into()).spawn(move || {
        let mut puffer = [MaybeUninit::uninit(); 4096];
        loop {
            let (mut treffer, mut neu) = (false, false);
            // Hört niemand mehr zu, endet der Faden spätestens nach einer halben Minute, auch wenn sich nie etwas ändert
            loop { let bereit = poll(&mut [PollFd::new(&fd, PollFlags::IN)], Some(&Timespec { tv_sec: 30, tv_nsec: 0 })); if tx.is_closed() { return } match bereit { Ok(0) | Err(rustix::io::Errno::INTR) => {} Ok(_) => break, Err(_) => return } }
            { let mut l = inotify::Reader::new(&fd, &mut puffer); loop {
                match l.next() { Ok(e) => { let n = e.file_name().map(|n| n.to_bytes().to_vec()); if let Some(n) = n { for (w, name, ordner) in &wer { if *w == e.wd() && name.as_encoded_bytes() == n { treffer = true; neu |= ordner } } } if e.events().contains(inotify::ReadFlags::IGNORED) { neu = true; treffer = true } } Err(rustix::io::Errno::INTR) => {} Err(_) => return }
                if l.is_buffer_empty() { break }
            } }
            if neu { wer = anmelden(&fd); if wer.is_empty() { return } }
            // Voll heisst: Es steht schon eine Meldung an
            if treffer && matches!(tx.try_send(()), Err(mpsc::error::TrySendError::Closed(()))) { return }
        }
    }).ok()?;
    Some(rx)
}
/// Wartet auf die nächste Änderung, höchstens `sekunden` lang. Ohne inotify wird nachgesehen. `true`: Es hat sich etwas geändert
pub async fn warten(rx: &mut Option<mpsc::Receiver<()>>, sekunden: u64) -> bool {
    let frist = std::time::Duration::from_secs(sekunden); match rx { Some(r) => match tokio::time::timeout(frist, r.recv()).await { Ok(Some(())) => return true, Ok(None) => *rx = None, Err(_) => {} }, None => tokio::time::sleep(frist.min(std::time::Duration::from_secs(2))).await } false
}
#[cfg(test)]
mod tests { use super::*; use std::time::Duration;
    #[tokio::test] async fn meldet_ersetzen_und_neuen_ordner() {
        let o = std::env::temp_dir().join(format!("sui-waechter-{}", std::process::id())); let _ = std::fs::remove_dir_all(&o); std::fs::create_dir_all(o.join("a")).unwrap(); let mut rx = dateien(vec![o.join("a/x"), o.join("b/y")]).unwrap(); let gleich = Duration::from_secs(2);
        std::fs::write(o.join("a/fremd"), "1").unwrap(); assert!(tokio::time::timeout(Duration::from_millis(200), rx.recv()).await.is_err(), "fremde Datei");
        std::fs::write(o.join("a/neu"), "1").unwrap(); std::fs::rename(o.join("a/neu"), o.join("a/x")).unwrap(); assert_eq!(tokio::time::timeout(gleich, rx.recv()).await, Ok(Some(())));
        std::fs::create_dir(o.join("b")).unwrap(); assert_eq!(tokio::time::timeout(gleich, rx.recv()).await, Ok(Some(()))); tokio::time::sleep(Duration::from_millis(100)).await; while rx.try_recv().is_ok() {}
        std::fs::write(o.join("b/y"), "1").unwrap(); assert_eq!(tokio::time::timeout(gleich, rx.recv()).await, Ok(Some(()))); std::fs::remove_dir_all(o).unwrap();
    } }
