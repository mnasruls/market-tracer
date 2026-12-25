use std::{future::Future, time::Duration};

use tokio::time::sleep;
use tokio_util::{sync::CancellationToken, task::TaskTracker};
use tracing::error;

/// Runs a background job until shutdown, restarting it if it panics or returns.
pub fn supervise<F, Fut>(
    tracker: &TaskTracker,
    shutdown: &CancellationToken,
    name: &'static str,
    job: F,
) where
    F: Fn() -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let shutdown = shutdown.clone();
    tracker.spawn(async move {
        loop {
            let mut running = tokio::spawn(job());
            tokio::select! {
                () = shutdown.cancelled() => {
                    running.abort();
                    return;
                }
                result = &mut running => error!(name, ?result, "background job stopped, restarting"),
            }
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = sleep(Duration::from_secs(5)) => {}
            }
        }
    });
}

/// Exponential backoff with jitter, reset after a success.
pub struct Backoff {
    attempt: u32,
}

impl Backoff {
    const MAX_SECONDS: f64 = 60.0;

    pub fn new() -> Self {
        Self { attempt: 0 }
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    pub fn next_delay(&mut self) -> Duration {
        let ceiling = 2f64.powi(self.attempt.min(10) as i32).min(Self::MAX_SECONDS);
        self.attempt = self.attempt.saturating_add(1);
        Duration::from_secs_f64(ceiling * rand::random_range(0.5..1.0))
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_to_a_limit_and_resets() {
        let mut backoff = Backoff::new();
        assert!(backoff.next_delay() <= Duration::from_secs(1));
        for _ in 0..50 {
            assert!(backoff.next_delay() <= Duration::from_secs(60));
        }
        assert!(backoff.next_delay() >= Duration::from_secs(30));
        backoff.reset();
        assert!(backoff.next_delay() <= Duration::from_secs(1));
    }
}
