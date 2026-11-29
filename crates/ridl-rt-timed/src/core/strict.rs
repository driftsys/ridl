//! The state of one strict periodic signal (`@Xms`).

use alloc::vec::Vec;

use ridl_rt::contract::Ordinal;

use super::{Send, Write};
use crate::plan::Micros;

/// A committed value that the next tick sends.
enum Latest {
    Set(Vec<u8>),
    Invalidate,
}

pub(super) struct StrictState {
    period: Micros,
    /// The time of the first send; `None` before it, or after it failed.
    t0: Option<Micros>,
    /// The index `n` of the next tick, at `t0 + n * period`.
    next_tick: u64,
    /// The time of the last send that the inner port accepted, as far as the
    /// core knows: a refused send restores the value before it.
    last_send: Micros,
    /// The value of `last_send` before the most recent send.
    prev_send: Micros,
    /// The newest value committed since the last send.
    latest: Option<Latest>,
}

impl StrictState {
    pub(super) fn new(period: Micros) -> Self {
        StrictState {
            period,
            t0: None,
            next_tick: 1,
            last_send: Micros(0),
            prev_send: Micros(0),
            latest: None,
        }
    }

    /// Whether a committed value is not sent yet. A tick that would only
    /// send a `touch` is not pending.
    // The timers of a later change call this.
    #[allow(dead_code)]
    pub(super) fn has_unsent(&self) -> bool {
        self.latest.is_some()
    }

    /// The most recent send was refused. If it was the first send, forget
    /// `t0`, so that the next committed write is a first write. Otherwise the
    /// refused send does not count for the X/2 spacing: `last_send` returns to
    /// the time of the send before it.
    pub(super) fn send_failed(&mut self) {
        if self.t0 == Some(self.last_send) && self.next_tick == 1 {
            self.t0 = None;
        } else {
            self.last_send = self.prev_send;
        }
    }

    pub(super) fn write(
        &mut self,
        ordinal: Ordinal,
        write: Write,
        now: Micros,
        out: &mut Vec<Send>,
    ) {
        let value = match write {
            Write::Touch => return,
            Write::Set(bytes) => Latest::Set(bytes),
            Write::Invalidate => Latest::Invalidate,
        };
        if self.t0.is_none() {
            out.push(send_of(ordinal, value));
            self.t0 = Some(now);
            self.next_tick = 1;
            self.prev_send = now;
            self.last_send = now;
            self.latest = None;
        } else {
            self.latest = Some(value);
        }
    }

    /// The time of the next anchored tick.
    pub(super) fn deadline(&self) -> Option<Micros> {
        let t0 = self.t0?;
        Some(Micros(t0.0.saturating_add(
            self.next_tick.saturating_mul(self.period.0),
        )))
    }

    pub(super) fn due(&mut self, ordinal: Ordinal, now: Micros, out: &mut Vec<Send>) {
        let (Some(t0), Some(tick)) = (self.t0, self.deadline()) else {
            return;
        };
        if now < tick {
            return;
        }
        // X/2, rounded up so that no interval is below X/2.
        if now - self.last_send >= Micros(self.period.0.div_ceil(2)) {
            out.push(match self.latest.take() {
                Some(value) => send_of(ordinal, value),
                None => Send::Touch(ordinal),
            });
            self.prev_send = self.last_send;
            self.last_send = now;
        }
        // Skip every tick that is not after `now`; the anchor stays `t0`.
        self.next_tick = (now - t0).0 / self.period.0 + 1;
    }
}

fn send_of(ordinal: Ordinal, value: Latest) -> Send {
    match value {
        Latest::Set(bytes) => Send::Set(ordinal, bytes),
        Latest::Invalidate => Send::Invalidate(ordinal),
    }
}
