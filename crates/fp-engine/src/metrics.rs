//! Live metrics (Overview cards) as a [`Stream`] source.

use std::time::Duration;

use fp_model::{LiveMessage, MetricsSample};
use fp_platform::MetricsSampler;

use crate::stream::{Source, Stream};
use crate::Ring;

/// History kept in memory (2 minutes at 1 Hz).
pub const HISTORY_LEN: usize = 120;
/// Samples replayed to a new subscriber, so sparklines aren't empty after navigation.
pub const BACKLOG_LEN: usize = 60;
/// History older than this is dropped on restart: a gap would draw a misleading line.
const STALE_AFTER: Duration = Duration::from_secs(10);

pub struct MetricsSource(Box<dyn MetricsSampler>);

impl Source for MetricsSource {
    type Msg = LiveMessage;
    type Memory = Ring<MetricsSample>;

    fn prime(&mut self) {
        self.0.prime();
    }

    fn tick(&mut self) -> LiveMessage {
        LiveMessage::Sample { sample: self.0.sample() }
    }

    fn remember(history: &mut Ring<MetricsSample>, msg: &LiveMessage) {
        if let LiveMessage::Sample { sample } = msg {
            history.push(sample.clone());
        }
    }

    fn welcome(history: &Ring<MetricsSample>) -> LiveMessage {
        LiveMessage::Backlog { samples: history.recent(BACKLOG_LEN).cloned().collect() }
    }

    fn on_idle(history: &mut Ring<MetricsSample>, idle: Duration) {
        if idle > STALE_AFTER {
            history.clear();
        }
    }
}

/// The Overview's live readings.
pub type LiveSampler = Stream<MetricsSource>;

pub fn live_sampler(sampler: Box<dyn MetricsSampler>, interval: Duration) -> LiveSampler {
    Stream::new("live-sampler", MetricsSource(sampler), Ring::with_capacity(HISTORY_LEN), interval)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stream::test_support::{eventually, VecSink};
    use fp_platform::mock::MockPlatform;
    use fp_platform::Platform;
    use std::sync::atomic::Ordering;
    use std::thread;

    const TICK: Duration = Duration::from_millis(10);

    fn samples(sink: &VecSink<LiveMessage>) -> usize {
        let got = sink.got.lock().unwrap();
        got.iter().filter(|m| matches!(m, LiveMessage::Sample { .. })).count()
    }

    fn setup() -> (MockPlatform, LiveSampler) {
        let p = MockPlatform::new(vec![10.0, 20.0, 30.0]);
        let s = live_sampler(p.sampler(), TICK);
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
    fn unsubscribe_all_stops_the_thread() {
        let (p, s) = setup();
        let (a, b) = (VecSink::default(), VecSink::default());
        s.subscribe(Box::new(a.clone()));
        s.subscribe(Box::new(b.clone()));
        eventually("samples", || samples(&a) >= 2);
        s.unsubscribe_all();
        assert_eq!(s.subscriber_count(), 0);
        eventually("thread exit", || !s.is_running());
        let taken = p.samples_taken.load(Ordering::SeqCst);
        thread::sleep(TICK * 10);
        assert_eq!(p.samples_taken.load(Ordering::SeqCst), taken, "sampled after unsubscribe_all");
    }

    #[test]
    fn streams_backlog_then_samples_and_stops_on_unsubscribe() {
        let (p, s) = setup();
        let sink = VecSink::default();
        let id = s.subscribe(Box::new(sink.clone()));
        assert!(matches!(sink.got.lock().unwrap()[0], LiveMessage::Backlog { .. }));
        eventually("3 samples", || samples(&sink) >= 3);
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
        eventually("first sample", || samples(&sink) >= 1);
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
        eventually("history", || samples(&first) >= 4);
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
        eventually("first sample", || samples(&sink) >= 1);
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
