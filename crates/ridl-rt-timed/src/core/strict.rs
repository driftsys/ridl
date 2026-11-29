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
    /// The time of the last send.
    last_send: Micros,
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
            latest: None,
        }
    }

    /// Whether a committed value is not sent yet. A tick that would only
    /// send a `touch` is not pending.
    pub(super) fn has_unsent(&self) -> bool {
        self.latest.is_some()
    }

    /// The first send was refused: forget `t0`, so that the next committed
    /// write is a first write. A later send failure changes nothing.
    pub(super) fn first_send_failed(&mut self) {
        if self.t0 == Some(self.last_send) && self.next_tick == 1 {
            self.t0 = None;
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
        if now - self.last_send >= Micros(self.period.0 / 2) {
            out.push(match self.latest.take() {
                Some(value) => send_of(ordinal, value),
                None => Send::Touch(ordinal),
            });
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
