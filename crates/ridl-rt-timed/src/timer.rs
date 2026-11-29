//! The timer that sends held values and queued events when their time comes.

use std::sync::{Arc, PoisonError};
use std::time::Duration;

use crate::core::DrainReport;
use crate::plan::Micros;
use crate::shared::{lock, Shared, State};

/// The timer of one wrapper.
///
/// A timer that is dropped without running makes the next call on the wrapper
/// return `Detached`. A wrapper whose timer never runs loses the latest value
/// of a signal that the producer wrote last, so run the timer.
#[must_use = "a timer that does not run leaves held values unsent"]
pub struct Timer<W> {
    shared: Arc<Shared<W>>,
}

impl<W> Timer<W> {
    pub(crate) fn new(shared: Arc<Shared<W>>) -> Self {
        Timer { shared }
    }

    /// Marks the timer as started, as `run_blocking` does on entry. The thread
    /// shortcut calls it before it spawns the thread.
    pub(crate) fn mark_started(&self) {
        self.shared.mark_started();
    }

    /// A wake-up for any reason. Sends only when the earliest deadline has
    /// come: a wake-up by a notification with no deadline due sends no early
    /// refresh. Then publishes the next deadline.
    fn wake(shared: &Shared<W>, state: &mut State<W>, now: Micros) {
        if state.core.next_deadline().is_some_and(|d| d <= now) {
            let sends = state.core.due(now);
            shared.apply(state, sends, now);
        }
        shared.publish_deadline(&state.core);
    }

    /// One wake-up at the monotonic time `now`: sends every member whose
    /// deadline has come, then publishes the next deadline.
    pub(crate) fn step(&self, now: Micros) {
        self.shared.mark_started();
        let mut state = lock(&self.shared.state);
        let sends = state.core.due(now);
        self.shared.apply(&mut state, sends, now);
        self.shared.publish_deadline(&state.core);
    }

    /// Blocks the calling thread and sends held values and queued events when
    /// their time comes. It returns after every clone of the wrapper is
    /// dropped and the pending sends are done, or when the inner port is gone.
    ///
    /// The drain takes up to one `min` for a held signal value, up to one
    /// period for the unsent value of a strict signal, and up to the
    /// queue length times `min` for an event queue. An event with no TTL that
    /// the inner port keeps refusing is dropped after the `drain_limit` of the
    /// options, so the call always returns. The report counts what was not
    /// sent.
    pub fn run_blocking(self) -> DrainReport {
        self.shared.mark_started();
        let shared = &self.shared;
        let mut state = lock(&shared.state);
        let mut draining = false;
        loop {
            if shared.is_stopped() {
                // A stopped wrapper sends nothing more.
                return DrainReport::default();
            }
            let now = shared.now();
            if !draining && shared.no_clones() {
                draining = true;
                state.core.begin_drain(now);
            }
            Self::wake(shared, &mut state, now);
            if shared.is_stopped() || (draining && !state.core.has_pending()) {
                break;
            }
            state = match state.core.next_deadline() {
                // Nothing can come due, so a draining timer has nothing to wait
                // for.
                None if draining => {
                    debug_assert!(!state.core.has_pending(), "a pending send has a deadline");
                    break;
                }
                None => shared
                    .wake
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner),
                Some(deadline) => {
                    let wait = Duration::from_micros(deadline.0.saturating_sub(now.0));
                    shared
                        .wake
                        .wait_timeout(state, wait)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                }
            };
        }
        state.core.report().clone()
    }

    /// Runs one wake-up that a notification causes, at `micros` microseconds
    /// after the creation of the wrapper: it sends only if a deadline has come.
    /// It exists for the tests of this crate.
    #[doc(hidden)]
    pub fn __wake(&self, micros: u64) {
        self.shared.mark_started();
        let mut state = lock(&self.shared.state);
        Self::wake(&self.shared, &mut state, Micros(micros));
    }

    /// Runs one wake-up at `micros` microseconds after the creation of the
    /// wrapper. It exists for the tests of this crate.
    #[doc(hidden)]
    pub fn __step(&self, micros: u64) {
        self.step(Micros(micros));
    }
}

impl<W> Drop for Timer<W> {
    fn drop(&mut self) {
        self.shared.stop();
    }
}
