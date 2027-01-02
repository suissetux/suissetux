// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Faden für alles im Hintergrund, der beim Schliessen nicht aufhält.
//! Sonst wartet tokio auf jede angefangene Arbeit, zum Beispiel auf eine Namenssuche im Netz, die erst nach fünf Sekunden aufgibt: Das Fenster hinge so lange.
use iced::{Executor, time::Duration};
use std::future::Future;
/// So viel Zeit bekommt, was beim Schliessen noch läuft, etwa ein Wert, der gerade zum Monitor geht. Ist nichts offen, vergeht keine
pub const FRIST: Duration = Duration::from_millis(700);
pub struct Ablauf(Option<tokio::runtime::Runtime>);
impl Ablauf { fn lauf(&self) -> &tokio::runtime::Runtime { self.0.as_ref().expect("nur beim Beenden leer") } }
impl Executor for Ablauf {
    fn new() -> Result<Self, std::io::Error> { tokio::runtime::Runtime::new().map(|l| Self(Some(l))) }
    fn spawn(&self, f: impl Future<Output = ()> + Send + 'static) { drop(self.lauf().spawn(f)) }
    fn enter<R>(&self, f: impl FnOnce() -> R) -> R { let _in = self.lauf().enter(); f() }
    fn block_on<T>(&self, f: impl Future<Output = T>) -> T { self.lauf().block_on(f) }
}
impl Drop for Ablauf { fn drop(&mut self) { if let Some(l) = self.0.take() { l.shutdown_timeout(FRIST) } } }
#[cfg(test)]
mod tests {
    use super::*; use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Instant};
    #[test] fn schliessen_haelt_nicht_auf() {
        let a = Ablauf::new().unwrap(); a.spawn(async { let _ = tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_secs(5))).await; }); std::thread::sleep(Duration::from_millis(50)); let s = Instant::now(); drop(a); assert!(s.elapsed() < Duration::from_millis(1200), "{:?}", s.elapsed());
        // Kurzes wird noch fertig, und ohne offene Arbeit geht es sofort
        let fertig = Arc::new(AtomicBool::new(false)); let f = fertig.clone(); let a = Ablauf::new().unwrap(); a.spawn(async move { let _ = tokio::task::spawn_blocking(move || { std::thread::sleep(Duration::from_millis(150)); f.store(true, Ordering::SeqCst) }).await; }); std::thread::sleep(Duration::from_millis(50)); drop(a); assert!(fertig.load(Ordering::SeqCst));
        let a = Ablauf::new().unwrap(); let s = Instant::now(); drop(a); assert!(s.elapsed() < Duration::from_millis(200));
    }
}
