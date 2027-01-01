// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Die Uhr springt (gestellt, Zeitzone gewechselt, aus dem Standby erwacht): Die Anzeige wartet sonst bis zur nächsten vollen Minute
use super::*;

/// Der Kern bricht diesen Wecker ab, sobald jemand die Uhr stellt
pub fn gestellt(ev: Ev) {
    use rustix::{io::Errno, time::{Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create, timerfd_settime}};
    let Ok(f) = timerfd_create(TimerfdClockId::Realtime, TimerfdFlags::CLOEXEC) else { return };
    let weit = Itimerspec { it_interval: Timespec { tv_sec: 0, tv_nsec: 0 }, it_value: Timespec { tv_sec: 1 << 33, tv_nsec: 0 } };
    loop {
        if timerfd_settime(&f, TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET, &weit).is_err_and(|e| e != Errno::CANCELED) { return }
        let mut b = [0u8; 8]; match rustix::io::read(&f, &mut b) { Err(Errno::CANCELED) => if ev.send(Ereignis::Uhr).is_err() { return }, Err(Errno::INTR) => {} _ => return }
    }
}
pub async fn zone(c: &Connection, ev: Ev) -> Result<(), Fehler> {
    let mut erst = true;
    beobachten(c, &["type='signal',sender='org.freedesktop.timedate1',path='/org/freedesktop/timedate1',member='PropertiesChanged'"], None, || {
        let (ev, still) = (ev.clone(), std::mem::take(&mut erst));
        // chrono sieht höchstens einmal je Sekunde nach, ob eine andere Zeitzone gilt
        async move { if !still { tokio::time::sleep(Duration::from_millis(1100)).await; let _ = ev.send(Ereignis::Uhr); } }
    }).await
}
