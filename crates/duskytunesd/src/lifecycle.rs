use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;
use std::time::{Duration, Instant};

use tokio::sync::mpsc::UnboundedSender;

const DEFAULT_IDLE_EXIT_SECS: u64 = 60;

fn idle_exit_grace() -> Duration {
    let secs = std::env::var("DUSKYTUNESD_IDLE_EXIT_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&s| s > 0)
        .unwrap_or(DEFAULT_IDLE_EXIT_SECS);
    Duration::from_secs(secs)
}

struct IdleTimer {
    grace: Duration,
    deadline: Option<Instant>,
    playing: bool,
    clients: usize,
    downloading: bool,
}

impl IdleTimer {
    fn new(grace: Duration) -> Self {
        IdleTimer { grace, deadline: None, playing: false, clients: 0, downloading: false }
    }

    fn eligible(&self) -> bool {
        self.clients == 0 && !self.playing && !self.downloading
    }

    fn refresh(&mut self, now: Instant) {
        if self.eligible() {
            if self.deadline.is_none() {
                self.deadline = Some(now + self.grace);
            }
        } else {
            self.deadline = None;
        }
    }

    fn set_playing(&mut self, now: Instant, playing: bool) {
        self.playing = playing;
        self.refresh(now);
    }

    fn set_downloading(&mut self, now: Instant, downloading: bool) {
        self.downloading = downloading;
        self.refresh(now);
    }

    fn client_connected(&mut self, now: Instant) {
        self.clients += 1;
        self.refresh(now);
    }

    fn client_gone(&mut self, now: Instant) {
        self.clients = self.clients.saturating_sub(1);
        self.refresh(now);
    }

    fn expired(&self, now: Instant) -> bool {
        matches!(self.deadline, Some(d) if now >= d)
    }
}

pub struct Lifecycle {
    inner: Mutex<IdleTimer>,
    epoch: AtomicU64,
    quit: UnboundedSender<()>,
}

impl Lifecycle {
    pub fn new(quit: UnboundedSender<()>) -> Arc<Self> {
        let this = Arc::new(Lifecycle {
            inner: Mutex::new(IdleTimer::new(idle_exit_grace())),
            epoch: AtomicU64::new(0),
            quit,
        });
        this.apply(IdleTimer::refresh);
        this
    }

    pub fn playing_changed(self: &Arc<Self>, playing: bool) {
        self.apply(|t, now| t.set_playing(now, playing));
    }

    pub fn client_connected(self: &Arc<Self>) {
        self.apply(IdleTimer::client_connected);
    }

    pub fn client_gone(self: &Arc<Self>) {
        self.apply(IdleTimer::client_gone);
    }

    pub fn downloads_busy_changed(self: &Arc<Self>, busy: bool) {
        self.apply(|t, now| t.set_downloading(now, busy));
    }

    fn apply(self: &Arc<Self>, f: impl FnOnce(&mut IdleTimer, Instant)) {
        let (before, after) = {
            let mut timer = self.inner.lock();
            let before = timer.deadline;
            f(&mut timer, Instant::now());
            (before, timer.deadline)
        };
        match (before, after) {
            (None, Some(deadline)) => {
                let epoch = self.epoch.fetch_add(1, Ordering::AcqRel) + 1;
                self.schedule(epoch, deadline);
            }
            (Some(_), None) => {
                self.epoch.fetch_add(1, Ordering::AcqRel);
            }
            _ => {}
        }
    }

    fn schedule(self: &Arc<Self>, epoch: u64, deadline: Instant) {
        let this = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(deadline.saturating_duration_since(Instant::now())).await;
            if this.epoch.load(Ordering::Acquire) != epoch {
                return;
            }
            let expired = this.inner.lock().expired(Instant::now());
            if expired {
                tracing::info!(
                    "idle grace elapsed with no subscriber and nothing playing; exiting"
                );
                let _ = this.quit.send(());
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arms_cancels_expires_and_rearms() {
        let grace = Duration::from_secs(300);
        let t0 = Instant::now();
        let mut t = IdleTimer::new(grace);

        t.refresh(t0);
        let d0 = t.deadline.expect("armed when idle at startup");
        assert_eq!(d0, t0 + grace);
        assert!(!t.expired(t0));
        assert!(!t.expired(t0 + grace - Duration::from_secs(1)));

        t.client_connected(t0 + Duration::from_secs(10));
        assert!(t.deadline.is_none());
        assert!(!t.expired(t0 + grace * 2));

        t.set_playing(t0 + Duration::from_secs(20), true);
        t.client_gone(t0 + Duration::from_secs(30));
        assert!(t.deadline.is_none(), "playing keeps it alive with no client");

        let t1 = t0 + Duration::from_secs(40);
        t.set_playing(t1, false);
        let d1 = t.deadline.expect("re-armed when idle again");
        assert_eq!(d1, t1 + grace);

        assert!(!t.expired(d1 - Duration::from_secs(1)));
        assert!(t.expired(d1));
        assert!(t.expired(d1 + Duration::from_secs(5)));
    }

    #[test]
    fn a_download_in_flight_holds_the_daemon_open() {
        let grace = Duration::from_secs(300);
        let t0 = Instant::now();
        let mut t = IdleTimer::new(grace);

        t.refresh(t0);
        assert!(t.deadline.is_some());
        t.set_downloading(t0 + Duration::from_secs(5), true);
        assert!(t.deadline.is_none(), "an active download cancels the idle deadline");
        assert!(!t.expired(t0 + grace * 2), "no elapsed time expires it while downloading");

        let t1 = t0 + Duration::from_secs(30);
        t.set_downloading(t1, false);
        assert_eq!(t.deadline.expect("re-armed once downloads drain"), t1 + grace);
    }

    #[test]
    fn redundant_idle_events_do_not_push_out_the_deadline() {
        let grace = Duration::from_secs(300);
        let t0 = Instant::now();
        let mut t = IdleTimer::new(grace);
        t.refresh(t0);
        let armed = t.deadline.unwrap();
        t.set_playing(t0 + Duration::from_secs(60), false);
        assert_eq!(t.deadline.unwrap(), armed);
    }
}
