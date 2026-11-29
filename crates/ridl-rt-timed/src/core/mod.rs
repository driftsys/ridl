//! The timing core: pure code with no clock, no thread and no executor.
//!
//! The time is an argument, a monotonic count of microseconds. The core holds
//! the state of each member and decides what to send; the wrapper sends it.

use alloc::vec::Vec;

use ridl_rt::contract::Ordinal;
use ridl_rt::port::{RaiseError, WriteError};
use ridl_rt::trace::TraceContext;

use crate::options::TimingOptions;
use crate::plan::{MemberPlan, Micros};

mod signal;
#[cfg(test)]
mod signal_tests;
mod strict;
#[cfg(test)]
mod strict_tests;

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
    Raise(Ordinal, Vec<u8>, Option<TraceContext>),
}

/// A failure of an inner send that the wrapper reports to the core.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeferredError {
    Write(WriteError),
    Raise(RaiseError),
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
}

/// The state of every member that the wrapper times.
pub(crate) struct Core {
    members: Vec<(Ordinal, Slot)>,
}

impl Core {
    pub(crate) fn new(plan: Vec<(Ordinal, MemberPlan)>, _opts: &TimingOptions) -> Core {
        let members = plan
            .into_iter()
            .map(|(ordinal, plan)| {
                let slot = match plan {
                    MemberPlan::Range { min, max, margin } => {
                        Slot::Range(RangeState::new(min, max, margin))
                    }
                    MemberPlan::Strict { period } => Slot::Strict(StrictState::new(period)),
                    _ => Slot::Passive,
                };
                (ordinal, slot)
            })
            .collect();
        Core { members }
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
                Slot::Passive => None,
            })
            .min()
    }

    /// Whether a held value remains.
    pub(crate) fn has_pending(&self) -> bool {
        self.members.iter().any(|(_, slot)| match slot {
            Slot::Range(state) => state.has_held(),
            Slot::Strict(state) => state.has_unsent(),
            Slot::Passive => false,
        })
    }

    /// The most recent inner send of a member failed. A strict signal whose
    /// first send failed has no `t0`, so its next committed write is a first
    /// write again; a refused later send does not count for the X/2 spacing.
    pub(crate) fn on_send_failed(&mut self, ordinal: Ordinal, _err: DeferredError, _now: Micros) {
        if let Some((_, Slot::Strict(state))) = self.members.iter_mut().find(|(o, _)| *o == ordinal)
        {
            state.send_failed();
        }
    }
}
