//! The timing core: pure code with no clock, no thread and no executor.
//!
//! The time is an argument, a monotonic count of microseconds. The core holds
//! the state of each member and decides what to send; the wrapper sends it.

use alloc::vec::Vec;

use ridl_rt::contract::{InterfaceNo, Ordinal};
use ridl_rt::error::Contract;
use ridl_rt::port::{RaiseError, WriteError};
use ridl_rt::sample::Timestamp;
use ridl_rt::trace::TraceContext;

use crate::options::TimingOptions;
use crate::plan::{MemberPlan, Micros};

mod cores;
mod event;
#[cfg(test)]
mod event_tests;
mod signal;
#[cfg(test)]
mod signal_tests;
mod strict;
#[cfg(test)]
mod strict_tests;

#[cfg(feature = "std")]
pub(crate) use cores::Cores;
use event::EventState;
use signal::RangeState;
use strict::StrictState;

/// One write that a clone's `commit` hands to the core.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Write {
    Set(Vec<u8>),
    Invalidate,
    Touch,
}

/// The writes of one clone's `commit`. The last write of an ordinal wins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Staged(pub Vec<(Ordinal, Write)>);

/// One send that the core asks the wrapper to make on the inner port.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Send {
    Set(Ordinal, Vec<u8>),
    Invalidate(Ordinal),
    Touch(Ordinal),
    /// An event occurrence and the port time of its raise.
    Raise(Ordinal, Vec<u8>, Option<TraceContext>, Timestamp),
}

/// The failure of an inner send that no caller received: the first one of a
/// member is kept for `Timed::take_error` (a member of the outer interface) or
/// `Timed::take_error_of` (a member of a nested instance).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DeferredError {
    /// The inner port refused a signal send.
    Write(WriteError),
    /// The inner port refused an event send.
    Raise(RaiseError),
}

/// What `Core::on_raise` decided for an occurrence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Admit {
    /// The caller sends the occurrence to the inner port itself, at once.
    SendNow,
    /// The core holds the occurrence; a later `due` sends it.
    Queued,
}

/// What the wrapper did not send, per ordinal. An ordinal that has no entry
/// has a count of zero. The report of a nested instance is in `nested`, keyed
/// by interface number.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct DrainReport {
    /// Occurrences dropped because they waited longer than `max`.
    pub ttl_dropped: Vec<(Ordinal, usize)>,
    /// Occurrences with no TTL that were still queued when the drain limit
    /// passed.
    pub drain_dropped: Vec<(Ordinal, usize)>,
    /// Occurrences that `raise` refused with `Busy`.
    pub refused: Vec<(Ordinal, usize)>,
    /// Sends that the inner port refused, `Busy` excluded.
    pub send_failed: Vec<(Ordinal, usize)>,
    /// The report of each nested instance whose report is not empty, by
    /// interface number, in subtree order. The four lists above count the
    /// members of the outer interface only.
    pub nested: Vec<(InterfaceNo, DrainReport)>,
}

fn bump(counts: &mut Vec<(Ordinal, usize)>, ordinal: Ordinal, by: usize) {
    match counts.iter_mut().find(|(o, _)| *o == ordinal) {
        Some((_, n)) => *n += by,
        None => counts.push((ordinal, by)),
    }
}

/// The sends of one core call. One inner `commit` follows a non-empty `Sends`
/// that contains a signal send.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Sends(pub Vec<Send>);

enum Slot {
    /// A member that the core does not time.
    Passive,
    Range(RangeState),
    Strict(StrictState),
    Event(EventState),
}

/// The state of every member that the wrapper times.
pub(crate) struct Core {
    members: Vec<(Ordinal, Slot)>,
    /// The first failure of each member that `take_error` has not returned.
    errors: Vec<(Ordinal, DeferredError)>,
    report: DrainReport,
}

impl Core {
    pub(crate) fn new(plan: Vec<(Ordinal, MemberPlan)>, opts: &TimingOptions) -> Core {
        let members = plan
            .into_iter()
            .map(|(ordinal, plan)| {
                let slot = match plan {
                    MemberPlan::Range { min, max, margin } => {
                        Slot::Range(RangeState::new(min, max, margin))
                    }
                    MemberPlan::Strict { period } => Slot::Strict(StrictState::new(period)),
                    MemberPlan::Event {
                        min,
                        ttl,
                        margin,
                        floor,
                    } => Slot::Event(EventState::new(min, ttl, margin, floor, opts)),
                    MemberPlan::Untimed => Slot::Passive,
                };
                (ordinal, slot)
            })
            .collect();
        Core {
            members,
            errors: Vec::new(),
            report: DrainReport::default(),
        }
    }

    /// A clone's commit: its staged writes reach the members.
    pub(crate) fn on_commit(&mut self, staged: Staged, now: Micros) -> Sends {
        let mut out = Vec::new();
        let writes = staged.0;
        for (index, (ordinal, write)) in writes.iter().enumerate() {
            if writes[index + 1..]
                .iter()
                .any(|(later, _)| later == ordinal)
            {
                continue;
            }
            match self.members.iter_mut().find(|(o, _)| o == ordinal) {
                Some((_, Slot::Range(state))) => {
                    state.write(*ordinal, write.clone(), now, &mut out);
                }
                Some((_, Slot::Strict(state))) => {
                    state.write(*ordinal, write.clone(), now, &mut out);
                }
                _ => {}
            }
        }
        Sends(out)
    }

    /// The timer woke up: send every member whose deadline has come, and
    /// every refresh that is due within its early window. A strict tick less
    /// than half a period after the signal's last send sends nothing.
    pub(crate) fn due(&mut self, now: Micros) -> Sends {
        let mut out = Vec::new();
        for (ordinal, slot) in &mut self.members {
            match slot {
                Slot::Range(state) => state.due(*ordinal, now, &mut out),
                Slot::Strict(state) => state.due(*ordinal, now, &mut out),
                Slot::Event(state) => state.due(*ordinal, now, &mut self.report, &mut out),
                Slot::Passive => {}
            }
        }
        Sends(out)
    }

    /// The earliest time at which `due` has something to send.
    pub(crate) fn next_deadline(&self) -> Option<Micros> {
        self.members
            .iter()
            .filter_map(|(_, slot)| match slot {
                Slot::Range(state) => state.deadline(),
                Slot::Strict(state) => state.deadline(),
                Slot::Event(state) => state.deadline(),
                Slot::Passive => None,
            })
            .min()
    }

    /// Whether a held value remains.
    pub(crate) fn has_pending(&self) -> bool {
        self.members.iter().any(|(_, slot)| match slot {
            Slot::Range(state) => state.has_held(),
            Slot::Strict(state) => state.has_unsent(),
            Slot::Event(state) => state.has_queued(),
            Slot::Passive => false,
        })
    }

    /// An event occurrence arrives. `Admit::SendNow` makes the caller send it
    /// to the inner port at once: only when no `min` window is open and the
    /// event's queue is empty, so that no occurrence overtakes a queued one.
    /// Otherwise the occurrence joins the queue if its projected send time is
    /// at most `now + max - margin` and the queue holds fewer than `max_queue`
    /// occurrences; if not, the result is `RaiseError::Busy`. An ordinal that
    /// is not a timed event is refused with `Contract::UnknownInteraction`.
    pub(crate) fn on_raise(
        &mut self,
        ordinal: Ordinal,
        bytes: &[u8],
        trace: Option<TraceContext>,
        stamp: Timestamp,
        now: Micros,
    ) -> Result<Admit, RaiseError> {
        let Some((_, Slot::Event(state))) = self.members.iter_mut().find(|(o, _)| *o == ordinal)
        else {
            return Err(RaiseError::Contract(Contract::UnknownInteraction));
        };
        let result = state.raise(bytes, trace, stamp, now);
        if result.is_err() {
            bump(&mut self.report.refused, ordinal, 1);
        }
        result
    }

    /// The inner port answered `Busy` to the most recent send of an event, a
    /// `Send::Raise` that the core or `on_raise` produced. Nothing was
    /// published, so the occurrence returns to the head of its queue, no
    /// window applies, and `due` tries again after
    /// `max(1 ms, min(floor, min))`, where `floor` is the margin floor of the
    /// member.
    pub(crate) fn on_inner_busy(&mut self, ordinal: Ordinal, send: Send, now: Micros) {
        if let Some((_, Slot::Event(state))) = self.members.iter_mut().find(|(o, _)| *o == ordinal)
        {
            state.inner_busy(ordinal, send, now);
        }
    }

    /// The inner port accepted the most recent send of an event: a run of
    /// `Busy` answers ends, so the drain limit counts again from the next one.
    pub(crate) fn on_inner_sent(&mut self, ordinal: Ordinal) {
        if let Some((_, Slot::Event(state))) = self.members.iter_mut().find(|(o, _)| *o == ordinal)
        {
            state.inner_sent();
        }
    }

    /// The inner port refused an occurrence that `on_raise` admitted with
    /// `Admit::SendNow`, and the caller returns that refusal to its own caller.
    /// The occurrence is not queued, no window applies, and no deferred error
    /// is recorded.
    pub(crate) fn on_raise_refused(&mut self, ordinal: Ordinal) {
        if let Some((_, Slot::Event(state))) = self.members.iter_mut().find(|(o, _)| *o == ordinal)
        {
            state.send_failed();
        }
    }

    /// Starts the drain at `now`. The queue of an event with no TTL that the
    /// inner port refused with `Busy` is dropped by `due` `drain_limit` after
    /// the later of `now` and the first refusal of the current run of
    /// refusals.
    pub(crate) fn begin_drain(&mut self, now: Micros) {
        for (_, slot) in &mut self.members {
            if let Slot::Event(state) = slot {
                state.begin_drain(now);
            }
        }
    }

    /// What was dropped, refused or failed so far.
    pub(crate) fn report(&self) -> &DrainReport {
        &self.report
    }

    /// The number of occurrences that wait in the queues of all events.
    pub(crate) fn queued(&self) -> usize {
        self.members
            .iter()
            .map(|(_, slot)| match slot {
                Slot::Event(state) => state.queued(),
                _ => 0,
            })
            .sum()
    }

    /// Whether the queue of an event has room for one more occurrence, as far
    /// as `max_queue` goes. A `raise` can still return `Busy` for its
    /// projected send time. An ordinal that is not an event has no room.
    pub(crate) fn room_freed(&self, ordinal: Ordinal) -> bool {
        match self.members.iter().find(|(o, _)| *o == ordinal) {
            Some((_, Slot::Event(state))) => state.room(),
            _ => false,
        }
    }

    /// The time from which a `raise` of the event that `on_raise` refused with
    /// `Busy` for its projected send time can be admitted, or `None` when
    /// only a send from the queue can admit it.
    pub(crate) fn admit_after(&self, ordinal: Ordinal, now: Micros) -> Option<Micros> {
        match self.members.iter().find(|(o, _)| *o == ordinal) {
            Some((_, Slot::Event(state))) => state.admit_after(now),
            _ => None,
        }
    }

    /// The delay before a retry of an event send that the inner port refused
    /// with `Busy`.
    pub(crate) fn inner_retry(&self, ordinal: Ordinal) -> Option<Micros> {
        match self.members.iter().find(|(o, _)| *o == ordinal) {
            Some((_, Slot::Event(state))) => Some(state.retry_delay()),
            _ => None,
        }
    }

    /// The first failure of a member that was not returned yet.
    pub(crate) fn take_error(&mut self, ordinal: Ordinal) -> Option<DeferredError> {
        let index = self.errors.iter().position(|(o, _)| *o == ordinal)?;
        Some(self.errors.remove(index).1)
    }

    /// The most recent inner send of a member was refused, `Busy` of an event
    /// excepted (`on_inner_busy` takes that). The caller reports a failure for
    /// the member's most recent send, in send order, before any later `due`.
    /// The core records the first failure for `take_error` and counts every
    /// one in the report. A failed event send opens no window. A strict signal
    /// whose first send failed has no `t0`, so its next committed write is a
    /// first write again; a refused later send does not count for the X/2
    /// spacing.
    pub(crate) fn on_send_failed(&mut self, ordinal: Ordinal, err: DeferredError, _now: Micros) {
        if !self.errors.iter().any(|(o, _)| *o == ordinal) {
            self.errors.push((ordinal, err));
        }
        bump(&mut self.report.send_failed, ordinal, 1);
        match self.members.iter_mut().find(|(o, _)| *o == ordinal) {
            Some((_, Slot::Range(state))) => state.send_failed(),
            Some((_, Slot::Strict(state))) => state.send_failed(),
            Some((_, Slot::Event(state))) => state.send_failed(),
            _ => {}
        }
    }
}
