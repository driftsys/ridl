//! The state of one range signal (`@[min..max]`).

use alloc::vec::Vec;

use ridl_rt::contract::Ordinal;

use super::{Send, Write};
use crate::plan::Micros;

/// A value held until the end of the `min` window.
enum Held {
    Set(Vec<u8>),
    Invalidate,
}

pub(super) struct RangeState {
    min: Micros,
    max: Option<Micros>,
    margin: Micros,
    /// The time of the last publication; `None` before the first write.
    last: Option<Micros>,
    /// The end of the `min` window that the last publication opened.
    window_end: Micros,
    held: Option<Held>,
    /// A `touch` arrived inside the window: the refresh is due at its end.
    touch_marked: bool,
    /// `last`, `window_end` and `touch_marked` before the most recent send.
    before_send: (Option<Micros>, Micros, bool),
}

impl RangeState {
    pub(super) fn new(min: Option<Micros>, max: Option<Micros>, margin: Micros) -> Self {
        RangeState {
            min: min.unwrap_or(Micros(0)),
            max,
            margin,
            last: None,
            window_end: Micros(0),
            held: None,
            touch_marked: false,
            before_send: (None, Micros(0), false),
        }
    }

    // The timers of a later change call this.
    #[allow(dead_code)]
    pub(super) fn has_held(&self) -> bool {
        self.held.is_some()
    }

    /// The most recent send was refused, so nothing was published: no `min`
    /// window applies. A refused first write leaves the signal unwritten. After
    /// an earlier publication, `last` stays at the time of the refused send, so
    /// that the refresh countdown restarts and the timer does not retry at once.
    pub(super) fn send_failed(&mut self) {
        let (last, window_end, touch_marked) = self.before_send;
        if last.is_none() {
            self.last = None;
        }
        self.window_end = window_end;
        self.touch_marked = touch_marked;
    }

    fn publish(&mut self, now: Micros) {
        self.before_send = (self.last, self.window_end, self.touch_marked);
        self.last = Some(now);
        self.window_end = now + self.min;
        self.touch_marked = false;
    }

    pub(super) fn write(
        &mut self,
        ordinal: Ordinal,
        write: Write,
        now: Micros,
        out: &mut Vec<Send>,
    ) {
        match write {
            Write::Touch => {
                if self.last.is_none() || self.held.is_some() {
                    return;
                }
                if now < self.window_end {
                    self.touch_marked = true;
                } else {
                    out.push(Send::Touch(ordinal));
                    self.publish(now);
                }
            }
            Write::Set(bytes) => self.value(Held::Set(bytes), ordinal, now, out),
            Write::Invalidate => self.value(Held::Invalidate, ordinal, now, out),
        }
    }

    fn value(&mut self, value: Held, ordinal: Ordinal, now: Micros, out: &mut Vec<Send>) {
        if self.held.is_some() || now < self.window_end {
            self.held = Some(value);
        } else {
            out.push(send_of(ordinal, value));
            self.publish(now);
        }
    }

    /// The time at which the member next has something to send.
    pub(super) fn deadline(&self) -> Option<Micros> {
        let last = self.last?;
        if self.held.is_some() || self.touch_marked {
            return Some(self.window_end);
        }
        let max = self.max?;
        Some((last + max - self.margin).max(self.window_end))
    }

    /// `min(margin, (max - margin) / 2)`: how early a refresh may ride along
    /// with another wake-up.
    fn early_window(&self) -> Micros {
        match self.max {
            Some(max) => self.margin.min(Micros((max - self.margin).0 / 2)),
            None => Micros(0),
        }
    }

    pub(super) fn due(&mut self, ordinal: Ordinal, now: Micros, out: &mut Vec<Send>) {
        let Some(deadline) = self.deadline() else {
            return;
        };
        let early =
            self.held.is_none() && now >= self.window_end && deadline <= now + self.early_window();
        if deadline > now && !early {
            return;
        }
        out.push(match self.held.take() {
            Some(value) => send_of(ordinal, value),
            None => Send::Touch(ordinal),
        });
        self.publish(now);
    }
}

fn send_of(ordinal: Ordinal, value: Held) -> Send {
    match value {
        Held::Set(bytes) => Send::Set(ordinal, bytes),
        Held::Invalidate => Send::Invalidate(ordinal),
    }
}
