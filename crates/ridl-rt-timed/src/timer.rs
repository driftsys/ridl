//! The timer that sends held values and queued events when their time comes.

use std::sync::Arc;

use crate::plan::Micros;
use crate::shared::{lock, Shared};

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

    /// One wake-up at the monotonic time `now`: sends every member whose
    /// deadline has come, then publishes the next deadline.
    pub(crate) fn step(&self, now: Micros) {
        self.shared.mark_started();
        let mut state = lock(&self.shared.state);
        let sends = state.core.due(now);
        self.shared.apply(&mut state, sends, now);
        self.shared.publish_deadline(&state.core);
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
