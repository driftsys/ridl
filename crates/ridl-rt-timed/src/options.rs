//! The options of the wrapper.

use core::time::Duration;

use crate::plan::Micros;

/// The tunable parameters of the wrapper.
///
/// The options cannot change `min` or `max` of a member: those come only from
/// the member descriptors. A larger margin only makes refreshes earlier, so the
/// margin builders accept any value, and building the plan refuses a result
/// that cannot be met.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingOptions {
    pub(crate) margin_ratio: f32,
    pub(crate) margin_floor: Micros,
    pub(crate) max_queue: usize,
    pub(crate) drain_limit: Micros,
}

impl Default for TimingOptions {
    /// A margin ratio of 0.10, a margin floor of 10 ms, a queue of 64 events
    /// and a drain limit of 5 s.
    fn default() -> Self {
        TimingOptions {
            margin_ratio: 0.10,
            margin_floor: Micros::from_duration(Duration::from_millis(10)),
            max_queue: 64,
            drain_limit: Micros::from_duration(Duration::from_secs(5)),
        }
    }
}

impl TimingOptions {
    /// Sets the share of `max` that the margin takes at least.
    pub fn margin_ratio(mut self, ratio: f32) -> Self {
        self.margin_ratio = ratio;
        self
    }

    /// Sets the least margin, which is capped at half of `max`.
    pub fn margin_floor(mut self, floor: Duration) -> Self {
        self.margin_floor = Micros::from_duration(floor);
        self
    }

    /// Sets the number of events that one queue holds.
    pub fn max_queue(mut self, max_queue: usize) -> Self {
        self.max_queue = max_queue;
        self
    }

    /// Sets the longest time that a drain waits for queued events.
    pub fn drain_limit(mut self, limit: Duration) -> Self {
        self.drain_limit = Micros::from_duration(limit);
        self
    }
}
