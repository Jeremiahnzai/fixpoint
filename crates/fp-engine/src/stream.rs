//! A live stream (spec §6.1): one background thread per stream, running only while at
//! least one subscriber is attached **and** the app isn't paused (window minimised).
//! Otherwise there is no thread and no timer: zero work. One message per interval, so
//! each stream stays under the 4 messages/s IPC budget.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// What a stream produces, and what it remembers for subscribers that join later.
pub trait Source: Send + 'static {
    type Msg: Clone + Send + 'static;
    /// Kept between ticks (history, last full list) to greet late subscribers.
    type Memory: Send + 'static;

    /// Take a baseline before the first tick and after every pause (rates need two reads).
    fn prime(&mut self);
    fn tick(&mut self) -> Self::Msg;
    fn remember(memory: &mut Self::Memory, msg: &Self::Msg);
    /// The first message a new subscriber gets. Called under the lock: keep it cheap.
    fn welcome(memory: &Self::Memory) -> Self::Msg;
    /// The stream hasn't ticked for `idle`; drop memory that would now mislead.
    fn on_idle(_memory: &mut Self::Memory, _idle: Duration) {}
}

/// Where messages go (a Tauri `Channel` in the app, a vector in tests).
pub trait Sink<M>: Send {
    /// `false` means the receiver is gone; the subscription is then dropped.
    fn send(&self, msg: M) -> bool;
}

pub struct Stream<S: Source> {
    shared: Arc<Shared<S>>,
}

struct Shared<S: Source> {
    state: Mutex<State<S>>,
    wake: Condvar,
    interval: Duration,
    name: &'static str,
}

/// Subscribers by id, in subscription order.
type Subscribers<M> = Vec<(u32, Box<dyn Sink<M>>)>;

struct State<S: Source> {
    /// `None` while the thread holds it.
    source: Option<S>,
    memory: S::Memory,
    subs: Subscribers<S::Msg>,
    next_id: u32,
    paused: bool,
    running: bool,
    last_tick: Option<Instant>,
}

impl<S: Source> State<S> {
    fn should_run(&self) -> bool {
        !self.paused && !self.subs.is_empty()
    }

    fn forget_if_idle(&mut self) {
        if let Some(t) = self.last_tick {
            S::on_idle(&mut self.memory, t.elapsed());
        }
    }
}

fn lock<S: Source>(shared: &Shared<S>) -> MutexGuard<'_, State<S>> {
    shared.state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<S: Source> Stream<S> {
    pub fn new(name: &'static str, source: S, memory: S::Memory, interval: Duration) -> Self {
        Self {
            shared: Arc::new(Shared {
                state: Mutex::new(State {
                    source: Some(source),
                    memory,
                    subs: Vec::new(),
                    next_id: 1,
                    paused: false,
                    running: false,
                    last_tick: None,
                }),
                wake: Condvar::new(),
                interval,
                name,
            }),
        }
    }

    /// Attach a receiver. It first gets the welcome message, then one message per interval.
    pub fn subscribe(&self, sink: Box<dyn Sink<S::Msg>>) -> u32 {
        let mut st = lock(&self.shared);
        st.forget_if_idle();
        let id = st.next_id;
        st.next_id = st.next_id.wrapping_add(1).max(1);
        if sink.send(S::welcome(&st.memory)) {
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

    /// Drop every subscriber. Used when the page (re)loads: its old channels can't receive
    /// any more, but sending to them still succeeds, so they would keep the thread alive.
    pub fn unsubscribe_all(&self) {
        let mut st = lock(&self.shared);
        st.subs.clear();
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
            st.forget_if_idle();
            self.ensure_running(&mut st);
        }
    }

    pub fn is_running(&self) -> bool {
        lock(&self.shared).running
    }

    /// Read what the stream remembers (e.g. recent samples for a scan). Keep `f` cheap: it
    /// runs under the stream's lock.
    pub fn with_memory<R>(&self, f: impl FnOnce(&S::Memory) -> R) -> R {
        f(&lock(&self.shared).memory)
    }

    pub fn subscriber_count(&self) -> usize {
        lock(&self.shared).subs.len()
    }

    fn ensure_running(&self, st: &mut State<S>) {
        if st.running || !st.should_run() || st.source.is_none() {
            return;
        }
        st.running = true;
        let shared = Arc::clone(&self.shared);
        let spawned = thread::Builder::new()
            .name(format!("fp-{}", self.shared.name))
            .spawn(move || run(&shared));
        if spawned.is_err() {
            // The source stays in `state`, so a later subscribe can try again.
            st.running = false;
        }
    }
}

fn run<S: Source>(shared: &Shared<S>) {
    let mut source = {
        let mut st = lock(shared);
        match st.source.take() {
            Some(s) => s,
            None => {
                st.running = false;
                return;
            }
        }
    };
    source.prime();
    loop {
        let st = lock(shared);
        let (mut st, _) = shared
            .wake
            .wait_timeout_while(st, shared.interval, |s| s.should_run())
            .unwrap_or_else(PoisonError::into_inner);
        if !st.should_run() {
            st.source = Some(source);
            st.running = false;
            return;
        }
        drop(st);

        let msg = source.tick();

        let mut st = lock(shared);
        S::remember(&mut st.memory, &msg);
        st.last_tick = Some(Instant::now());
        st.subs.retain(|(_, sink)| sink.send(msg.clone()));
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Collects messages; can be told to report itself gone.
    pub(crate) struct VecSink<M> {
        pub got: Arc<Mutex<Vec<M>>>,
        pub dead: Arc<AtomicBool>,
    }

    impl<M> Clone for VecSink<M> {
        fn clone(&self) -> Self {
            Self { got: Arc::clone(&self.got), dead: Arc::clone(&self.dead) }
        }
    }

    impl<M> Default for VecSink<M> {
        fn default() -> Self {
            Self { got: Arc::new(Mutex::new(Vec::new())), dead: Arc::new(AtomicBool::new(false)) }
        }
    }

    impl<M: Send> Sink<M> for VecSink<M> {
        fn send(&self, msg: M) -> bool {
            if self.dead.load(Ordering::SeqCst) {
                return false;
            }
            self.got.lock().unwrap().push(msg);
            true
        }
    }

    pub(crate) fn eventually(what: &str, mut cond: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(3);
        while !cond() {
            assert!(Instant::now() < deadline, "timed out waiting for: {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }
}
