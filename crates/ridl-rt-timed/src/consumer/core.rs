//! The deadline logic of a consumer, with no thread and no clock. The caller
//! passes the timestamps of the port.

use alloc::vec::Vec;
use ridl_rt::contract::{Kind, Member, Ordinal};
use ridl_rt::sample::Timestamp;

use super::Update;

/// The state of one signal that has a staleness bound.
struct Slot {
    ord: Ordinal,
    /// The staleness bound in microseconds.
    bound: i64,
    /// The deadline: the last stamp plus the bound. `None` before the first
    /// sample.
    deadline: Option<i64>,
    stale: bool,
}

/// The staleness deadlines of the signals of one interface.
pub(crate) struct Core {
    slots: Vec<Slot>,
}

impl Core {
    /// A core over the signals of `members` that declare a staleness bound.
    pub(crate) fn new(members: &'static [Member]) -> Core {
        let slots = members
            .iter()
            .filter(|m| m.kind == Kind::Signal)
            .filter_map(|m| {
                m.staleness_bound().map(|bound| Slot {
                    ord: m.ordinal,
                    bound: bound.0,
                    deadline: None,
                    stale: false,
                })
            })
            .collect();
        Core { slots }
    }

    /// Records a sample stamped `stamp`. Returns `Fresh` when the signal was
    /// stale.
    pub(crate) fn on_sample(&mut self, ord: Ordinal, stamp: Timestamp) -> Option<Update> {
        let slot = self.slots.iter_mut().find(|s| s.ord == ord)?;
        slot.deadline = Some(stamp.0.saturating_add(slot.bound));
        if slot.stale {
            slot.stale = false;
            Some(Update::Fresh { ord })
        } else {
            None
        }
    }

    /// The earliest deadline among the signals that are not stale.
    pub(crate) fn next_deadline(&self) -> Option<Timestamp> {
        self.slots
            .iter()
            .filter(|s| !s.stale)
            .filter_map(|s| s.deadline)
            .min()
            .map(Timestamp)
    }

    /// Appends one `Stale` to `out` for each signal whose deadline is before
    /// `now`. A signal is reported once until a sample arrives.
    pub(crate) fn due(&mut self, now: Timestamp, out: &mut Vec<Update>) {
        for slot in &mut self.slots {
            if let Some(deadline) = slot.deadline {
                if !slot.stale && now.0 > deadline {
                    slot.stale = true;
                    out.push(Update::Stale { ord: slot.ord });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_rt::contract::{Timing, TimingMode};
    use ridl_rt::sample::Duration;

    const A: Ordinal = Ordinal(1);
    const B: Ordinal = Ordinal(2);

    const fn signal(ordinal: Ordinal, timing: Option<Timing>) -> Member {
        Member {
            ordinal,
            kind: Kind::Signal,
            name: "s",
            timing,
            payloads: &[],
            streams: &[],
        }
    }

    const RANGE: Timing = Timing {
        mode: TimingMode::Range,
        min: None,
        max: Some(Duration(100)),
    };
    const STRICT: Timing = Timing {
        mode: TimingMode::StrictPeriodic,
        min: Some(Duration(100)),
        max: Some(Duration(100)),
    };
    static MEMBERS: [Member; 1] = [signal(A, Some(RANGE))];
    static STRICT_MEMBERS: [Member; 1] = [signal(A, Some(STRICT))];
    static UNBOUNDED: [Member; 1] = [signal(
        A,
        Some(Timing {
            mode: TimingMode::Range,
            min: Some(Duration(10)),
            max: None,
        }),
    )];
    static TWO: [Member; 2] = [signal(A, Some(RANGE)), signal(B, None)];

    fn due(core: &mut Core, now: i64) -> Vec<Update> {
        let mut out = Vec::new();
        core.due(Timestamp(now), &mut out);
        out
    }

    #[test]
    fn no_deadline_before_first_sample() {
        let mut core = Core::new(&MEMBERS);
        assert_eq!(core.next_deadline(), None);
        assert!(due(&mut core, i64::MAX).is_empty());
    }

    #[test]
    fn stale_once_past_deadline() {
        let mut core = Core::new(&MEMBERS);
        assert_eq!(core.on_sample(A, Timestamp(1000)), None);
        assert_eq!(core.next_deadline(), Some(Timestamp(1100)));
        assert!(due(&mut core, 1100).is_empty());
        assert_eq!(due(&mut core, 1101), [Update::Stale { ord: A }]);
        assert!(due(&mut core, 1200).is_empty());
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn sample_after_stale_yields_fresh() {
        let mut core = Core::new(&MEMBERS);
        core.on_sample(A, Timestamp(0));
        due(&mut core, 101);
        assert_eq!(
            core.on_sample(A, Timestamp(200)),
            Some(Update::Fresh { ord: A })
        );
        assert_eq!(core.next_deadline(), Some(Timestamp(300)));
        assert_eq!(core.on_sample(A, Timestamp(210)), None);
    }

    #[test]
    fn touch_with_same_value_resets_deadline() {
        let mut core = Core::new(&MEMBERS);
        core.on_sample(A, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(100)));
        core.on_sample(A, Timestamp(50));
        assert_eq!(core.next_deadline(), Some(Timestamp(150)));
        assert!(due(&mut core, 120).is_empty());
    }

    #[test]
    fn strict_uses_two_periods() {
        let mut core = Core::new(&STRICT_MEMBERS);
        core.on_sample(A, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(200)));
    }

    #[test]
    fn unbounded_member_never_stale() {
        let mut core = Core::new(&UNBOUNDED);
        assert_eq!(core.on_sample(A, Timestamp(0)), None);
        assert_eq!(core.next_deadline(), None);
        assert!(due(&mut core, i64::MAX).is_empty());
        let mut core = Core::new(&TWO);
        core.on_sample(B, Timestamp(0));
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn deadline_saturates() {
        let mut core = Core::new(&MEMBERS);
        core.on_sample(A, Timestamp(i64::MAX));
        assert_eq!(core.next_deadline(), Some(Timestamp(i64::MAX)));
        assert!(due(&mut core, i64::MAX).is_empty());
    }

    #[test]
    fn earliest_deadline_of_several_signals() {
        static BOTH: [Member; 2] = [signal(A, Some(RANGE)), signal(B, Some(STRICT))];
        let mut core = Core::new(&BOTH);
        core.on_sample(A, Timestamp(0));
        core.on_sample(B, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(100)));
        assert_eq!(due(&mut core, 101), [Update::Stale { ord: A }]);
        assert_eq!(core.next_deadline(), Some(Timestamp(200)));
    }
}
