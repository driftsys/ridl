//! The deadline logic of a consumer, with no thread and no clock. The caller
//! passes the timestamps of the port.

use alloc::vec::Vec;
use ridl_rt::contract::{InterfaceNo, Kind, Member, Ordinal, Tolerance};
use ridl_rt::sample::Timestamp;

use super::Update;

/// The state of one signal that has a staleness bound.
struct Slot {
    iface: InterfaceNo,
    ord: Ordinal,
    /// The staleness bound in microseconds.
    bound: i64,
    /// The deadline: the last stamp plus the bound. `None` before the first
    /// sample.
    deadline: Option<i64>,
    stale: bool,
}

/// The staleness deadlines of the signals of one interface and of its nested
/// instances. A signal is identified by its interface number and its ordinal,
/// because an instance may reuse the ordinals of the outer interface.
pub(crate) struct Core {
    /// The number of the outer interface. Its items use the `Update`
    /// variants without an interface number.
    outer: InterfaceNo,
    slots: Vec<Slot>,
}

impl Core {
    /// A core over the signals that declare a staleness bound in each
    /// `(number, members)` entry. `outer` is the number of the outer
    /// interface. `tolerance_of` gives the tolerance of each signal by its
    /// interface number and ordinal, which the core reads once when it builds
    /// the slot of that signal.
    pub(crate) fn new(
        outer: InterfaceNo,
        entries: &[(InterfaceNo, &'static [Member])],
        mut tolerance_of: impl FnMut(InterfaceNo, Ordinal) -> Tolerance,
    ) -> Core {
        let mut slots = Vec::new();
        for &(iface, members) in entries {
            for m in members.iter().filter(|m| m.kind == Kind::Signal) {
                if let Some(bound) = m.staleness_bound_with(&tolerance_of(iface, m.ordinal)) {
                    slots.push(Slot {
                        iface,
                        ord: m.ordinal,
                        bound: bound.0,
                        deadline: None,
                        stale: false,
                    });
                }
            }
        }
        Core { outer, slots }
    }

    /// Records a sample stamped `stamp`. Returns `Fresh` (`InstanceFresh` for a
    /// signal of an instance) when the signal was stale. A stamp older than
    /// the newest one seen changes nothing.
    pub(crate) fn on_sample(
        &mut self,
        iface: InterfaceNo,
        ord: Ordinal,
        stamp: Timestamp,
    ) -> Option<Update> {
        let outer = self.outer;
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.iface == iface && s.ord == ord)?;
        let deadline = stamp.0.saturating_add(slot.bound);
        // A stamp that is not newer than the newest one seen leaves the
        // deadline and the stale flag as they are: the value is still old.
        if slot.deadline.is_some_and(|old| deadline <= old) {
            return None;
        }
        slot.deadline = Some(deadline);
        if slot.stale {
            slot.stale = false;
            Some(if iface == outer {
                Update::Fresh { ord }
            } else {
                Update::InstanceFresh { iface, ord }
            })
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
    /// `now`: `Stale` for the outer interface, `InstanceStale` for an
    /// instance. A signal is reported once until a sample arrives.
    pub(crate) fn due(&mut self, now: Timestamp, out: &mut Vec<Update>) {
        let outer = self.outer;
        for slot in &mut self.slots {
            if let Some(deadline) = slot.deadline {
                if !slot.stale && now.0 > deadline {
                    slot.stale = true;
                    out.push(if slot.iface == outer {
                        Update::Stale { ord: slot.ord }
                    } else {
                        Update::InstanceStale {
                            iface: slot.iface,
                            ord: slot.ord,
                        }
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ridl_rt::contract::{Timing, TimingMode, Tolerance};
    use ridl_rt::sample::Duration;

    const NO: InterfaceNo = InterfaceNo(1);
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
    static WITH_EVENT: [Member; 1] = [Member {
        kind: Kind::Event,
        ..signal(A, Some(RANGE))
    }];

    fn new(members: &'static [Member]) -> Core {
        Core::new(NO, &[(NO, members)], |_, _| Tolerance::EXACT)
    }

    fn due(core: &mut Core, now: i64) -> Vec<Update> {
        let mut out = Vec::new();
        core.due(Timestamp(now), &mut out);
        out
    }

    #[test]
    fn no_deadline_before_first_sample() {
        let mut core = new(&MEMBERS);
        assert_eq!(core.next_deadline(), None);
        assert!(due(&mut core, i64::MAX).is_empty());
    }

    #[test]
    fn stale_once_past_deadline() {
        let mut core = new(&MEMBERS);
        assert_eq!(core.on_sample(NO, A, Timestamp(1000)), None);
        assert_eq!(core.next_deadline(), Some(Timestamp(1100)));
        assert!(due(&mut core, 1100).is_empty());
        assert_eq!(due(&mut core, 1101), [Update::Stale { ord: A }]);
        assert!(due(&mut core, 1200).is_empty());
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn sample_after_stale_yields_fresh() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(0));
        due(&mut core, 101);
        assert_eq!(
            core.on_sample(NO, A, Timestamp(200)),
            Some(Update::Fresh { ord: A })
        );
        assert_eq!(core.next_deadline(), Some(Timestamp(300)));
        assert_eq!(core.on_sample(NO, A, Timestamp(210)), None);
    }

    #[test]
    fn newer_stamp_moves_deadline() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(100)));
        core.on_sample(NO, A, Timestamp(50));
        assert_eq!(core.next_deadline(), Some(Timestamp(150)));
        assert!(due(&mut core, 120).is_empty());
    }

    #[test]
    fn older_stamp_keeps_later_deadline() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(100));
        assert_eq!(core.on_sample(NO, A, Timestamp(50)), None);
        assert_eq!(core.next_deadline(), Some(Timestamp(200)));
    }

    #[test]
    fn older_stamp_after_stale_yields_nothing() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(100));
        assert_eq!(due(&mut core, 201), [Update::Stale { ord: A }]);
        assert_eq!(core.on_sample(NO, A, Timestamp(50)), None);
        assert_eq!(core.next_deadline(), None);
        assert!(due(&mut core, 1000).is_empty());
    }

    #[test]
    fn an_equal_stamp_after_stale_yields_nothing() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(100));
        assert_eq!(due(&mut core, 201), [Update::Stale { ord: A }]);
        assert_eq!(
            core.on_sample(NO, A, Timestamp(100)),
            None,
            "the same stamp is the same old value"
        );
        assert_eq!(core.next_deadline(), None, "the signal is still stale");
        assert!(due(&mut core, 1000).is_empty());
    }

    #[test]
    fn already_late_sample_yields_fresh_then_stale() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(0));
        due(&mut core, 101);
        assert_eq!(
            core.on_sample(NO, A, Timestamp(200)),
            Some(Update::Fresh { ord: A })
        );
        assert_eq!(due(&mut core, 301), [Update::Stale { ord: A }]);
    }

    #[test]
    fn event_member_has_no_deadline() {
        let mut core = new(&WITH_EVENT);
        assert_eq!(core.on_sample(NO, A, Timestamp(0)), None);
        assert_eq!(core.next_deadline(), None);
        assert!(due(&mut core, i64::MAX).is_empty());
    }

    #[test]
    fn strict_uses_two_periods() {
        let mut core = new(&STRICT_MEMBERS);
        core.on_sample(NO, A, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(200)));
    }

    #[test]
    fn unbounded_member_never_stale() {
        let mut core = new(&UNBOUNDED);
        assert_eq!(core.on_sample(NO, A, Timestamp(0)), None);
        assert_eq!(core.next_deadline(), None);
        assert!(due(&mut core, i64::MAX).is_empty());
        let mut core = new(&TWO);
        core.on_sample(NO, B, Timestamp(0));
        assert_eq!(core.next_deadline(), None);
    }

    #[test]
    fn deadline_saturates() {
        let mut core = new(&MEMBERS);
        core.on_sample(NO, A, Timestamp(i64::MAX));
        assert_eq!(core.next_deadline(), Some(Timestamp(i64::MAX)));
        assert!(due(&mut core, i64::MAX).is_empty());
    }

    #[test]
    fn earliest_deadline_of_several_signals() {
        static BOTH: [Member; 2] = [signal(A, Some(RANGE)), signal(B, Some(STRICT))];
        let mut core = new(&BOTH);
        core.on_sample(NO, A, Timestamp(0));
        core.on_sample(NO, B, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(100)));
        assert_eq!(due(&mut core, 101), [Update::Stale { ord: A }]);
        assert_eq!(core.next_deadline(), Some(Timestamp(200)));
    }

    const RANGE_1S: Timing = Timing {
        mode: TimingMode::Range,
        min: Some(Duration(100_000)),
        max: Some(Duration(1_000_000)),
    };
    const STRICT_100MS: Timing = Timing {
        mode: TimingMode::StrictPeriodic,
        min: Some(Duration(100_000)),
        max: Some(Duration(100_000)),
    };

    #[test]
    fn a_range_signal_takes_its_allowance() {
        static M: [Member; 1] = [signal(A, Some(RANGE_1S))];
        let tolerance = Tolerance::EXACT.allowance_floor(Duration(50_000)).unwrap();
        let mut core = Core::new(NO, &[(NO, &M)], |_, _| tolerance);
        core.on_sample(NO, A, Timestamp(0));
        assert_eq!(core.next_deadline(), Some(Timestamp(1_050_000)));
        assert!(due(&mut core, 1_050_000).is_empty());
        assert_eq!(due(&mut core, 1_050_001), [Update::Stale { ord: A }]);
    }

    #[test]
    fn a_strict_signal_takes_its_factor() {
        static M: [Member; 1] = [signal(A, Some(STRICT_100MS))];
        let tolerance = Tolerance::EXACT.periodic_factor(1.5).unwrap();
        let mut core = Core::new(NO, &[(NO, &M)], |_, _| tolerance);
        core.on_sample(NO, A, Timestamp(0));
        assert!(due(&mut core, 150_000).is_empty());
        assert_eq!(due(&mut core, 150_001), [Update::Stale { ord: A }]);
    }

    #[test]
    fn each_ordinal_takes_its_own_tolerance() {
        static M: [Member; 2] = [signal(A, Some(RANGE)), signal(B, Some(RANGE))];
        let wide = Tolerance::EXACT.allowance_floor(Duration(50)).unwrap();
        let mut core = Core::new(NO, &[(NO, &M)], |_, ord| {
            if ord == B {
                wide
            } else {
                Tolerance::EXACT
            }
        });
        core.on_sample(NO, A, Timestamp(0));
        core.on_sample(NO, B, Timestamp(0));
        assert_eq!(due(&mut core, 101), [Update::Stale { ord: A }]);
        assert_eq!(due(&mut core, 151), [Update::Stale { ord: B }]);
    }
}
