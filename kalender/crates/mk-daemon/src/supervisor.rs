// Original: SuisseTux, https://github.com/suissetux/suissetux · © 2026 SuisseTux · GPL-3.0-or-later mit Zusatz nach Ziffer 7 (LIZENZ-ZUSATZ.md): Dieser Vermerk muss erhalten bleiben.
//! Überwacht die dauerhaften Aufgaben des Dienstes (Erinnerungen, Benachrichtigungsaktionen, Abgleich).
//!
//! Stürzt eine ab, wird sie nach kurzer Wartezeit neu gestartet. Hilft das nicht, endet der ganze
//! Dienst mit Fehler, und systemd (`Restart=on-failure`) startet ihn frisch. Ein Dienst, der zwar
//! läuft, aber nicht mehr erinnert, wäre der schlechteste Fall.

use mk_core::i18n::tf;
use std::future::Future;
use std::time::{Duration, Instant};

use anyhow::{Error, Result, anyhow};

pub struct Policy {
    /// Wartezeit vor dem ersten Neustart; verdoppelt sich bei jedem weiteren im Zeitfenster.
    pub delay: Duration,
    /// So viele Neustarts innerhalb von `window` sind erlaubt.
    pub restarts: usize,
    pub window: Duration,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { delay: Duration::from_secs(1), restarts: 5, window: Duration::from_secs(10 * 60) }
    }
}

/// Beendet die Aufgabe, wenn die Überwachung selbst endet.
struct AbortOnDrop<T>(tokio::task::JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Lässt `start()` dauerhaft laufen. Kehrt nur zurück, wenn es keinen Sinn mehr hat:
/// die Aufgabe meldet `Err` (nicht behebbar) oder sie endet zu oft (Absturz oder unerwartetes `Ok`).
pub async fn supervise<F, Fut>(name: &str, policy: Policy, mut start: F) -> Error
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<()>> + Send + 'static,
{
    let mut failures: Vec<Instant> = Vec::new();
    loop {
        let mut task = AbortOnDrop(tokio::spawn(start()));
        match (&mut task.0).await {
            Ok(Ok(())) => tracing::error!("{name}: unerwartet beendet"),
            Ok(Err(e)) => return e.context(format!("{name} beendet")),
            Err(e) => tracing::error!("{name}: abgestürzt ({e})"),
        }
        let now = Instant::now();
        failures.retain(|t| now - *t < policy.window);
        failures.push(now);
        if failures.len() > policy.restarts {
            return anyhow!(tf!(CrashedOften, name, failures.len()));
        }
        tokio::time::sleep(policy.delay * 2u32.pow(failures.len() as u32 - 1)).await;
        tracing::info!("{name}: Neustart");
    }
}

/// Führt `f` in einem eigenen Thread mit eigener Laufzeit aus. Endet mit dem Thread – auch, wenn er
/// abstürzt –, damit [`supervise`] ihn neu starten kann.
pub async fn in_thread<F, Fut>(name: &str, f: F) -> Result<()>
where
    F: FnOnce() -> Fut + Send + 'static,
    Fut: Future<Output = ()>,
{
    let (alive, gone) = tokio::sync::oneshot::channel::<()>();
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
    std::thread::Builder::new().name(name.into()).spawn(move || {
        let _alive = alive; // wird am Ende des Threads freigegeben, auch bei einem Absturz
        rt.block_on(f());
    })?;
    let _ = gone.await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn kurz(restarts: usize) -> Policy {
        Policy { delay: Duration::from_millis(1), restarts, window: Duration::from_secs(60) }
    }

    #[tokio::test]
    async fn startet_nach_absturz_und_unerwartetem_ende_neu() {
        let n = Arc::new(AtomicUsize::new(0));
        let laeuft = Arc::new(tokio::sync::Notify::new());
        let (n2, l2) = (n.clone(), laeuft.clone());
        let w = tokio::spawn(async move {
            supervise("Test", kurz(5), move || {
                let (n, l) = (n2.clone(), l2.clone());
                async move {
                    match n.fetch_add(1, Ordering::SeqCst) {
                        0 => panic!("Absturz mit Absicht (Test)"),
                        1 => Ok(()),
                        _ => {
                            l.notify_one();
                            std::future::pending().await
                        }
                    }
                }
            })
            .await
        });
        tokio::time::timeout(Duration::from_secs(5), laeuft.notified()).await.expect("läuft wieder");
        assert_eq!(n.load(Ordering::SeqCst), 3);
        assert!(!w.is_finished());
        w.abort();
    }

    #[tokio::test]
    async fn gibt_nach_zu_vielen_abstuerzen_auf() {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let e = supervise("Test", kurz(3), move || {
            n2.fetch_add(1, Ordering::SeqCst);
            async { panic!("Absturz mit Absicht (Test)") }
        })
        .await;
        assert_eq!(n.load(Ordering::SeqCst), 4, "ein Start und drei Neustarts");
        assert!(e.to_string().contains("Test ist 4 Mal"), "{e}");
        // Nicht behebbar: sofort aufgeben
        let e = supervise("Test", kurz(3), || async { Err(anyhow!("Bus weg")) }).await;
        assert!(format!("{e:#}").contains("Bus weg"));
    }

    #[tokio::test]
    async fn absturz_im_thread_wird_bemerkt() {
        let n = Arc::new(AtomicUsize::new(0));
        let n2 = n.clone();
        let e = supervise("Test", kurz(2), move || {
            let n = n2.clone();
            in_thread("test", move || async move {
                n.fetch_add(1, Ordering::SeqCst);
                panic!("Absturz mit Absicht (Test)")
            })
        });
        tokio::time::timeout(Duration::from_secs(5), e).await.expect("Ende des Threads bemerkt");
        assert_eq!(n.load(Ordering::SeqCst), 3);
    }
}
