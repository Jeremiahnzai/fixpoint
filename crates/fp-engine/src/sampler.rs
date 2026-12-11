//! Live sampler (spec §6.1).
//!
//! Runs a background thread only while at least one subscriber is attached **and** the app
//! isn't paused (window minimised). Otherwise there is no thread and no timer: zero work.
//! One sample per interval (1 Hz for live views), so each stream stays under 4 messages/s.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use fp_model::{LiveMessage, MetricsSample};
use fp_platform::MetricsSampler;

use crate::Ring;

/// Where samples go (a Tauri `Channel` in the app, a vector in tests).
pub trait SampleSink: Send {
    /// `false` means the receiver is gone; the subscription is then dropped.
    fn send(&self, msg: LiveMessage) -> bool;
}

/// History kept in memory (2 minutes at 1 Hz).
pub const HISTORY_LEN: usize = 120;
/// Samples replayed to a new subscriber, so sparklines aren't empty after navigation.
pub const BACKLOG_LEN: usize = 60;
/// History older than this is dropped on restart: a gap would draw a misleading line.
const STALE_AFTER: Duration = Duration::from_secs(10);

pub struct LiveSampler {
    shared: Arc<Shared>,
}

struct Shared {
    state: Mutex<State>,
    wake: Condvar,
    interval: Duration,
}

struct State {
    sampler: Option<Box<dyn MetricsSampler>>,
    subs: Vec<(u32, Box<dyn SampleSink>)>,
    next_id: u32,
    paused: bool,
    running: bool,
    history: Ring<MetricsSample>,
    last_sample: Option<Instant>,
}

impl State {
    fn should_run(&self) -> bool {
        !self.paused && !self.subs.is_empty()
    }

    fn drop_stale_history(&mut self) {
        if self.last_sample.is_some_and(|t| t.elapsed() > STALE_AFTER) {
            self.history.clear();
            self.last_sample = None;
        }
    }
}

fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LiveSampler {
    pub fn new(sampler: Box<dyn MetricsSampler>, interval: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    sampler: Some(sampler),
                    subs: Vec::new(),
                    next_id: 1,
                    paused: false,
                    running: false,
                    history: Ring::with_capacity(HISTORY_LEN),
                    last_sample: None,
                }),
                wake: Condvar::new(),
                interval,
            }),
        }
    }

    /// Attach a receiver. It first gets the recent history, then one sample per interval.
    pub fn subscribe(&self, sink: Box<dyn SampleSink>) -> u32 {
        let mut st = lock(&self.shared);
        st.drop_stale_history();
        let samples: Vec<MetricsSample> = st.history.recent(BACKLOG_LEN).cloned().collect();
        let id = st.next_id;
        st.next_id = st.next_id.wrapping_add(1).max(1);
        if sink.send(LiveMessage::Backlog { samples }) {
            st.subs.push((id, sink));
        }
        self.ensure_running(&mut st);
        id
    }

    pub fn unsubscribe(&self, id: u32) {
        let mut st = lock(&self.shared);
        st.subs.retain(|(sid, _)| *sid != id);
        self.shared.wake.notify_all();
    }

    /// Pause while the window is minimised. The thread exits; nothing runs until resumed.
    pub fn set_paused(&self, paused: bool) {
        let mut st = lock(&self.shared);
        if st.paused == paused {
            return;
        }
        st.paused = paused;
        if paused {
            self.shared.wake.notify_all();
        } else {
            st.drop_stale_history();
            self.ensure_running(&mut st);
        }
    }

    pub fn is_running(&self) -> bool {
        lock(&self.shared).running
    }

    pub fn subscriber_count(&self) -> usize {
        lock(&self.shared).subs.len()
    }

    fn ensure_running(&self, st: &mut State) {
        if st.running || !st.should_run() || st.sampler.is_none() {
            return;
        }
        st.running = true;
        let shared = Arc::clone(&self.shared);
        let spawned = thread::Builder::new()
            .name("fp-live-sampler".into())
            .spawn(move || run(&shared));
        if spawned.is_err() {
            // The sampler stays in `state`, so a later subscribe can try again.
            st.running = false;
        }
    }
}

fn run(shared: &Shared) {
    let mut sampler = {
        let mut st = lock(shared);
        match st.sampler.take() {
            Some(s) => s,
            None => {
                st.running = false;
                return;
            }
        }
    };
    sampler.prime();
    loop {
        let st = lock(shared);
        let (mut st, _) = shared
            .wake
            .wait_timeout_while(st, shared.interval, |s| s.should_run())
            .unwrap_or_else(PoisonError::into_inner);
        if !st.should_run() {
            st.sampler = Some(sampler);
            st.running = false;
            return;
        }
        drop(st);

        let sample = sampler.sample();

        let mut st = lock(shared);
        st.history.push(sample.clone());
        st.last_sample = Some(Instant::now());
        st.subs.retain(|(_, sink)| sink.send(LiveMessage::Sample { sample: sample.clone() }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fp_platform::mock::MockPlatform;
    use fp_platform::Platform;
    use std::sync::atomic::{AtomicBool, Ordering};

    const TICK: Duration = Duration::from_millis(10);

    #[derive(Clone, Default)]
    struct VecSink {
        got: Arc<Mutex<Vec<LiveMessage>>>,
        dead: Arc<AtomicBool>,
    }

    impl SampleSink for VecSink {
        fn send(&self, msg: LiveMessage) -> bool {
            if self.dead.load(Ordering::SeqCst) {
                return false;
            }
            self.got.lock().unwrap().push(msg);
            true
        }
    }

    impl VecSink {
        fn samples(&self) -> usize {
            let got = self.got.lock().unwrap();
            got.iter().filter(|m| matches!(m, LiveMessage::Sample { .. })).count()
        }
    }

    fn eventually(what: &str, mut cond: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !cond() {
            assert!(Instant::now() < deadline, "timed out waiting for: {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn setup() -> (MockPlatform, LiveSampler) {
        let p = MockPlatform::new(vec![10.0, 20.0, 30.0]);
        let s = LiveSampler::new(p.sampler(), TICK);
        (p, s)
    }

    #[test]
    fn does_no_work_without_subscribers() {
        let (p, s) = setup();
        thread::sleep(TICK * 10);
        assert!(!s.is_running());
        assert_eq!(p.samples_taken.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn streams_backlog_then_samples_and_stops_on_unsubscribe() {
        let (p, s) = setup();
        let sink = VecSink::default();
        let id = s.subscribe(Box::new(sink.clone()));
        assert!(matches!(sink.got.lock().unwrap()[0], LiveMessage::Backlog { .. }));
        eventually("3 samples", || sink.samples() >= 3);
        s.unsubscribe(id);
        eventually("thread exit", || !s.is_running());
        let taken = p.samples_taken.load(Ordering::SeqCst);
        thread::sleep(TICK * 10);
        assert_eq!(p.samples_taken.load(Ordering::SeqCst), taken, "sampled after unsubscribe");
    }

    #[test]
    fn pausing_stops_sampling_and_resuming_restarts() {
        let (p, s) = setup();
        let sink = VecSink::default();
        s.subscribe(Box::new(sink.clone()));
        eventually("first sample", || sink.samples() >= 1);
        s.set_paused(true);
        eventually("thread exit", || !s.is_running());
        let taken = p.samples_taken.load(Ordering::SeqCst);
        thread::sleep(TICK * 10);
        assert_eq!(p.samples_taken.load(Ordering::SeqCst), taken, "sampled while paused");
        s.set_paused(false);
        eventually("resumed", || p.samples_taken.load(Ordering::SeqCst) > taken);
    }

    #[test]
    fn late_subscriber_gets_history() {
        let (_p, s) = setup();
        let first = VecSink::default();
        s.subscribe(Box::new(first.clone()));
        eventually("history", || first.samples() >= 4);
        let second = VecSink::default();
        s.subscribe(Box::new(second.clone()));
        let got = second.got.lock().unwrap();
        let LiveMessage::Backlog { samples } = &got[0] else { panic!("expected backlog first") };
        assert!(samples.len() >= 4);
    }

    #[test]
    fn dead_receivers_are_dropped_and_sampling_stops() {
        let (_p, s) = setup();
        let sink = VecSink::default();
        s.subscribe(Box::new(sink.clone()));
        eventually("first sample", || sink.samples() >= 1);
        sink.dead.store(true, Ordering::SeqCst);
        eventually("subscriber dropped", || s.subscriber_count() == 0);
        eventually("thread exit", || !s.is_running());
    }

    #[test]
    fn history_is_bounded() {
        let mut r: Ring<u8> = Ring::with_capacity(HISTORY_LEN);
        for _ in 0..(HISTORY_LEN * 2) {
            r.push(0);
        }
        assert_eq!(r.len(), HISTORY_LEN);
    }
}
