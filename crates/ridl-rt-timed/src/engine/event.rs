//! The state of one event: a FIFO queue, a TTL and a minimum spacing.

use alloc::collections::VecDeque;
use alloc::vec::Vec;

use ridl_rt::contract::Ordinal;
use ridl_rt::port::RaiseError;
use ridl_rt::sample::Timestamp;
use ridl_rt::trace::TraceContext;

use super::{Admit, DrainReport, Send};
use crate::options::TimingOptions;
use crate::plan::Micros;

/// The shortest wait before a retry after an inner `Busy`.
const ONE_MS: Micros = Micros(1_000);

/// One occurrence that waits for its turn.
struct Queued {
    bytes: Vec<u8>,
    trace: Option<TraceContext>,
    /// The port time of the `raise`, which the send carries to the inner
    /// port.
    stamp: Timestamp,
    /// The time of the `raise` that created the occurrence. The TTL counts
    /// from it.
    raised_at: Micros,
}

pub(super) struct EventState {
    /// `0` when the event has no `min`.
    min: Micros,
    ttl: Option<Micros>,
    margin: Micros,
    retry: Micros,
    max_queue: usize,
    drain_limit: Micros,
    queue: VecDeque<Queued>,
    /// The end of the `min` window that the last send opened.
    window_end: Micros,
    /// The value of `window_end` before the most recent send.
    prev_window_end: Micros,
    /// After an inner `Busy`: the earliest time of the next try.
    retry_at: Micros,
    /// The `raised_at` of the occurrence that the most recent send carried.
    in_flight: Option<Micros>,
    drain_start: Option<Micros>,
    /// The time of the first of the inner `Busy` answers that no send has
    /// ended since.
    busy_since: Option<Micros>,
}

impl EventState {
    pub(super) fn new(
        min: Option<Micros>,
        ttl: Option<Micros>,
        margin: Micros,
        opts: &TimingOptions,
    ) -> Self {
        let min = min.unwrap_or(Micros(0));
        EventState {
            min,
            ttl,
            margin,
            // max(1 ms, min(margin_floor, min)); no `min` leaves the floor.
            retry: match min {
                Micros(0) => opts.margin_floor,
                min => opts.margin_floor.min(min),
            }
            .max(ONE_MS),
            max_queue: opts.max_queue,
            drain_limit: opts.drain_limit,
            queue: VecDeque::new(),
            window_end: Micros(0),
            prev_window_end: Micros(0),
            retry_at: Micros(0),
            in_flight: None,
            drain_start: None,
            busy_since: None,
        }
    }

    pub(super) fn has_queued(&self) -> bool {
        !self.queue.is_empty()
    }

    pub(super) fn queued(&self) -> usize {
        self.queue.len()
    }

    pub(super) fn room(&self) -> bool {
        self.queue.len() < self.max_queue
    }

    /// The delay of a retry after an inner `Busy`.
    pub(super) fn retry_delay(&self) -> Micros {
        self.retry
    }

    /// When a `raise` that was refused for its projected send time can be
    /// admitted, if a later time can admit it. `None` when the queue is full
    /// (a freed place admits it), when the event has no TTL, and when the
    /// queued occurrences alone already exceed the admission budget (a send
    /// from the queue admits it).
    pub(super) fn admit_after(&self, now: Micros) -> Option<Micros> {
        if !self.room() {
            return None;
        }
        let budget = self.ttl? - self.margin;
        let backlog = Micros(self.min.0.saturating_mul(self.queue.len() as u64));
        if backlog > budget {
            return None;
        }
        let at = self.ready_at() + backlog - budget;
        (at > now).then_some(at)
    }

    pub(super) fn begin_drain(&mut self, now: Micros) {
        self.drain_start.get_or_insert(now);
    }

    /// The inner port accepted a send: the run of refusals ends.
    pub(super) fn inner_sent(&mut self) {
        self.busy_since = None;
    }

    /// The time at which the drain drops what is queued: `drain_limit` after
    /// the later of the start of the drain and the first refusal of the
    /// current run of refusals. `None` when the event has a TTL, which bounds
    /// the drain itself, and when the inner port has not refused.
    fn drain_deadline(&self) -> Option<Micros> {
        if self.ttl.is_some() {
            return None;
        }
        let start = self.drain_start?.max(self.busy_since?);
        Some(start + self.drain_limit)
    }

    /// The time at which the head of the queue has its turn.
    fn ready_at(&self) -> Micros {
        self.window_end.max(self.retry_at)
    }

    /// The send of an occurrence at `now` opens a window.
    fn opened(&mut self, raised_at: Micros, now: Micros) {
        self.prev_window_end = self.window_end;
        self.window_end = now + self.min;
        self.in_flight = Some(raised_at);
    }

    pub(super) fn raise(
        &mut self,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
        now: Micros,
    ) -> Result<Admit, RaiseError> {
        if self.queue.is_empty() && now >= self.window_end {
            self.busy_since = None;
            self.opened(now, now);
            return Ok(Admit::SendNow);
        }
        // The new occurrence goes after every queued one, one `min` apart.
        // A timer that is late sends the head at `now`, and the later windows
        // start from that send, so the projection starts at `now` at the
        // earliest.
        let projected =
            self.ready_at().max(now) + Micros(self.min.0.saturating_mul(self.queue.len() as u64));
        let late = self
            .ttl
            .is_some_and(|ttl| projected > now + (ttl - self.margin));
        if late || !self.room() {
            return Err(RaiseError::Busy);
        }
        self.queue.push_back(Queued {
            bytes: bytes.to_vec(),
            trace,
            stamp,
            raised_at: now,
        });
        Ok(Admit::Queued)
    }

    /// The inner port answered `Busy` to the most recent send: nothing was
    /// published, so no window applies.
    pub(super) fn inner_busy(&mut self, ordinal: Ordinal, send: Send, now: Micros) {
        let Send::Raise(o, bytes, trace, stamp) = send else {
            return;
        };
        debug_assert_eq!(o, ordinal);
        self.window_end = self.prev_window_end;
        self.retry_at = now + self.retry;
        self.busy_since.get_or_insert(now);
        let raised_at = self.in_flight.take().unwrap_or(now);
        self.queue.push_front(Queued {
            bytes,
            trace,
            stamp,
            raised_at,
        });
    }

    /// The most recent send failed for a reason other than `Busy`: no window.
    pub(super) fn send_failed(&mut self) {
        self.window_end = self.prev_window_end;
        self.in_flight = None;
    }

    pub(super) fn deadline(&self) -> Option<Micros> {
        if self.queue.is_empty() {
            return None;
        }
        Some(match self.drain_deadline() {
            Some(drain) => self.ready_at().min(drain),
            None => self.ready_at(),
        })
    }

    pub(super) fn due(
        &mut self,
        ordinal: Ordinal,
        now: Micros,
        report: &mut DrainReport,
        out: &mut Vec<Send>,
    ) {
        if let Some(limit) = self.drain_deadline() {
            if now >= limit && !self.queue.is_empty() {
                let dropped = self.queue.len();
                tracing::warn!(
                    ordinal = ordinal.0,
                    dropped,
                    "the drain limit passed: queued occurrences are dropped"
                );
                super::bump(&mut report.drain_dropped, ordinal, dropped);
                self.queue.clear();
                return;
            }
        }
        if self.queue.is_empty() || now < self.ready_at() {
            return;
        }
        // The TTL applies when the occurrence's turn comes.
        while let Some(head) = self.queue.front() {
            let expired = self.ttl.is_some_and(|ttl| now - head.raised_at > ttl);
            if !expired {
                break;
            }
            self.queue.pop_front();
            tracing::warn!(
                ordinal = ordinal.0,
                "a queued occurrence waited longer than its TTL and is dropped"
            );
            super::bump(&mut report.ttl_dropped, ordinal, 1);
        }
        if let Some(head) = self.queue.pop_front() {
            self.opened(head.raised_at, now);
            out.push(Send::Raise(ordinal, head.bytes, head.trace, head.stamp));
        }
    }
}
