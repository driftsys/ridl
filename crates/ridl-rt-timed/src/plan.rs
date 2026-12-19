//! The per-member timing plan, derived from the member descriptors.

use alloc::vec::Vec;
use core::ops::{Add, Sub};

use ridl_rt::contract::{Interface, InterfaceNo, Kind, Member, Ordinal, TimingMode};

use crate::error::{TimedError, TimedWarning};
use crate::options::{Margin, TimingOptions};

/// Monotonic microseconds. The operators saturate instead of overflowing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Micros(pub u64);

impl Micros {
    pub(crate) fn from_duration(duration: core::time::Duration) -> Self {
        Micros(u64::try_from(duration.as_micros()).unwrap_or(u64::MAX))
    }
}

impl Add for Micros {
    type Output = Micros;
    fn add(self, rhs: Micros) -> Micros {
        Micros(self.0.saturating_add(rhs.0))
    }
}

impl Sub for Micros {
    type Output = Micros;
    fn sub(self, rhs: Micros) -> Micros {
        Micros(self.0.saturating_sub(rhs.0))
    }
}

/// How the wrapper handles one member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemberPlan {
    /// The wrapper never handles the member.
    Untimed,
    /// A signal under `@[min..max]`.
    Range {
        min: Option<Micros>,
        max: Option<Micros>,
        margin: Micros,
    },
    /// A signal under `@Xms`.
    Strict { period: Micros },
    /// An event.
    Event {
        min: Option<Micros>,
        ttl: Option<Micros>,
        margin: Micros,
        /// The margin floor of the member, which also sets the delay of a
        /// retry after an inner `Busy`.
        floor: Micros,
    },
}

/// The interfaces that one wrapper of `I` times: the outer interface first,
/// then the instances of `I::NESTED` in order. An instance whose number was
/// listed before, the outer number included, is skipped, so the first entry
/// of a number wins.
pub(crate) fn subtree<I: Interface>() -> Vec<(InterfaceNo, &'static str, &'static [Member])> {
    let mut entries = alloc::vec![(I::NUMBER, I::NAME, I::MEMBERS)];
    for instance in I::NESTED {
        if !entries
            .iter()
            .any(|(number, ..)| *number == instance.number)
        {
            entries.push((instance.number, instance.name, instance.members));
        }
    }
    entries
}

/// The members of the interface numbered `number` in the subtree of `I`, or
/// `None` when the subtree has no such number. It gives the answer of
/// [`subtree`] for that number without building the list: the outer number
/// first, then the first entry of `NESTED` that has the number.
pub(crate) fn members_of<I: Interface>(number: InterfaceNo) -> Option<&'static [Member]> {
    if number == I::NUMBER {
        return Some(I::MEMBERS);
    }
    I::NESTED
        .iter()
        .find(|instance| instance.number == number)
        .map(|instance| instance.members)
}

/// The shortest refresh interval and strict period the timer resolves.
const ONE_MS: Micros = Micros(1_000);

fn bound(duration: Option<ridl_rt::sample::Duration>) -> Option<Micros> {
    duration.map(|d| Micros(u64::try_from(d.0).unwrap_or(0)))
}

/// `max(ratio * max, min(floor, max / 2))`.
fn margin_of(max: Micros, margin: Margin) -> Micros {
    let by_ratio = Micros((max.0 as f64 * f64::from(margin.ratio)) as u64);
    let floor = margin.floor.min(Micros(max.0 / 2));
    by_ratio.max(floor)
}

/// The plan of every member, in descriptor order, and the build warnings.
pub(crate) type BuiltPlan = (Vec<(Ordinal, MemberPlan)>, Vec<TimedWarning>);

/// Derives the plan of every member, and the warnings for timings that the
/// wrapper meets only in part. A member with an entry in `margins` uses that
/// margin in place of the one of `opts`. `margins` holds one entry per member.
pub(crate) fn build_plan(
    members: &[Member],
    opts: &TimingOptions,
    margins: &[(Ordinal, Margin)],
) -> Result<BuiltPlan, TimedError> {
    let mut plans = Vec::with_capacity(members.len());
    let mut warnings = Vec::new();
    for member in members {
        let ordinal = member.ordinal;
        let plan = match member.kind {
            Kind::Command | Kind::Query | Kind::Fixed => MemberPlan::Untimed,
            Kind::Signal | Kind::Event => {
                let timing = member.timing;
                let min = timing.and_then(|t| bound(t.min));
                let max = timing.and_then(|t| bound(t.max));
                let strict = timing.is_some_and(|t| t.mode == TimingMode::StrictPeriodic);
                if strict && member.kind == Kind::Signal {
                    let period = max.or(min).unwrap_or(Micros(0));
                    if period < ONE_MS {
                        return Err(TimedError::PeriodTooShort { ordinal });
                    }
                    MemberPlan::Strict { period }
                } else {
                    let own = margins
                        .iter()
                        .find(|(o, _)| *o == ordinal)
                        .map_or_else(|| opts.margin(), |(_, m)| *m);
                    let margin = match max {
                        Some(max) => margin_of(max, own),
                        None => Micros(0),
                    };
                    if let Some(max) = max {
                        let refresh = max - margin;
                        if member.kind == Kind::Signal && refresh < ONE_MS {
                            return Err(TimedError::RefreshUnmeetable { ordinal });
                        }
                        if margin < own.floor {
                            warnings.push(TimedWarning::MarginBelowFloor { ordinal });
                        }
                        if min.is_some_and(|min| refresh < min) {
                            warnings.push(TimedWarning::MinBeyondRefresh { ordinal });
                        }
                    }
                    if member.kind == Kind::Signal {
                        MemberPlan::Range { min, max, margin }
                    } else {
                        MemberPlan::Event {
                            min,
                            ttl: max,
                            margin,
                            floor: own.floor,
                        }
                    }
                }
            }
        };
        plans.push((ordinal, plan));
    }
    Ok((plans, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::MemberMargins;
    use core::time::Duration;
    use ridl_rt::contract::Interface;
    use ridl_rt::contract::Timing;
    use ridl_rt::sample::Duration as Us;

    fn member(kind: Kind, mode: TimingMode, min: Option<u64>, max: Option<u64>) -> Member {
        Member {
            ordinal: Ordinal(1),
            kind,
            name: "m",
            timing: Some(Timing {
                mode,
                min: min.map(|v| Us(v as i64)),
                max: max.map(|v| Us(v as i64)),
            }),
            payloads: &[],
            streams: &[],
        }
    }

    fn signal(min: Option<u64>, max: Option<u64>) -> Member {
        member(Kind::Signal, TimingMode::Range, min, max)
    }

    fn plan_of(
        m: Member,
        opts: &TimingOptions,
    ) -> Result<(MemberPlan, Vec<TimedWarning>), TimedError> {
        let (plans, warnings) = build_plan(&[m], opts, &[])?;
        Ok((plans[0].1, warnings))
    }

    fn margin(plan: MemberPlan) -> Micros {
        match plan {
            MemberPlan::Range { margin, .. } | MemberPlan::Event { margin, .. } => margin,
            other => panic!("no margin in {other:?}"),
        }
    }

    #[test]
    fn margin_default_is_ten_percent_above_100ms() {
        let (plan, warnings) =
            plan_of(signal(None, Some(1_000_000)), &TimingOptions::default()).unwrap();
        assert_eq!(margin(plan), Micros(100_000));
        assert!(warnings.is_empty());
    }

    /// A plan of the members with `margins` and default options.
    fn plan_with(
        members: &[Member],
        margins: &[(Ordinal, Margin)],
    ) -> Result<BuiltPlan, TimedError> {
        build_plan(members, &TimingOptions::default(), margins)
    }

    fn at(ordinal: u32, mut m: Member) -> Member {
        m.ordinal = Ordinal(ordinal);
        m
    }

    #[test]
    fn member_margin_replaces_the_interface_margin() {
        let members = [
            at(1, signal(None, Some(1_000_000))),
            at(2, signal(None, Some(1_000_000))),
        ];
        let margins = [(Ordinal(1), Margin::new(0.25, Duration::from_millis(10)))];
        let (plans, _) = plan_with(&members, &margins).unwrap();
        assert_eq!(margin(plans[0].1), Micros(250_000));
        assert_eq!(margin(plans[1].1), Micros(100_000));
    }

    #[test]
    fn member_margin_floor_is_capped_at_half_max() {
        let members = [signal(None, Some(8_000))];
        let margins = [(Ordinal(1), Margin::new(0.0, Duration::from_millis(10)))];
        let (plans, warnings) = plan_with(&members, &margins).unwrap();
        assert_eq!(margin(plans[0].1), Micros(4_000));
        assert_eq!(
            warnings,
            [TimedWarning::MarginBelowFloor {
                ordinal: Ordinal(1)
            }]
        );
    }

    #[test]
    fn member_margin_can_make_a_refresh_unmeetable() {
        let members = [signal(None, Some(1_000_000))];
        let margins = [(Ordinal(1), Margin::new(0.9995, Duration::ZERO))];
        assert_eq!(
            plan_with(&members, &margins).map(|_| ()),
            Err(TimedError::RefreshUnmeetable {
                ordinal: Ordinal(1)
            })
        );
    }

    #[test]
    fn member_margin_applies_to_an_event() {
        let members = [member(Kind::Event, TimingMode::Range, None, Some(500_000))];
        let margins = [(Ordinal(1), Margin::new(0.2, Duration::ZERO))];
        let (plans, _) = plan_with(&members, &margins).unwrap();
        assert_eq!(margin(plans[0].1), Micros(100_000));
    }

    #[test]
    fn member_margin_on_a_strict_signal_has_no_effect() {
        let strict = member(
            Kind::Signal,
            TimingMode::StrictPeriodic,
            Some(10_000),
            Some(10_000),
        );
        let margins = [(Ordinal(1), Margin::new(0.9, Duration::from_secs(1)))];
        let (with, _) = plan_with(&[strict], &margins).unwrap();
        let (without, _) = plan_with(&[strict], &[]).unwrap();
        assert_eq!(with, without);
    }

    #[test]
    fn a_second_member_margin_replaces_the_first() {
        let margins = MemberMargins::<Probe>::default()
            .member::<ProbeA>(Margin::new(0.5, Duration::ZERO))
            .member::<ProbeA>(Margin::new(0.25, Duration::ZERO));
        assert_eq!(margins.entries().len(), 1, "one entry per member");
        let (plans, _) = plan_with(Probe::MEMBERS, &margins.entries_of(Probe::NUMBER)).unwrap();
        assert_eq!(margin(plans[0].1), Micros(250_000));
    }

    #[test]
    fn entries_for_two_members_are_both_kept_and_applied() {
        let margins = MemberMargins::<Probe>::default()
            .member::<ProbeA>(Margin::new(0.5, Duration::ZERO))
            .member::<ProbeB>(Margin::new(0.25, Duration::ZERO));
        assert_eq!(margins.entries().len(), 2);
        let (plans, _) = plan_with(Probe::MEMBERS, &margins.entries_of(Probe::NUMBER)).unwrap();
        assert_eq!(margin(plans[0].1), Micros(500_000));
        assert_eq!(margin(plans[1].1), Micros(250_000));
    }

    /// The member floor reaches the plan of an event, where it sets the retry
    /// delay after a `Busy`; an event with no entry keeps the options floor.
    #[test]
    fn an_event_plan_carries_the_floor_of_its_margin() {
        let members = [
            member(Kind::Event, TimingMode::Range, None, Some(500_000)),
            at(
                2,
                member(Kind::Event, TimingMode::Range, None, Some(500_000)),
            ),
        ];
        let margins = [(Ordinal(1), Margin::new(0.0, Duration::from_millis(3)))];
        let (plans, _) = plan_with(&members, &margins).unwrap();
        let floor = |plan: MemberPlan| match plan {
            MemberPlan::Event { floor, .. } => floor,
            other => panic!("not an event: {other:?}"),
        };
        assert_eq!(floor(plans[0].1), Micros(3_000));
        assert_eq!(floor(plans[1].1), Micros(10_000));
    }

    #[test]
    fn a_clone_of_member_margins_carries_the_entries() {
        let margins =
            MemberMargins::<Probe>::default().member::<ProbeA>(Margin::new(0.5, Duration::ZERO));
        let copy = margins.clone();
        assert_eq!(copy.entries(), margins.entries());
        assert_eq!(copy.entries().len(), 1);
    }

    /// The warning compares the margin with the floor of the member, not with
    /// the floor of the options (10 ms by default).
    #[test]
    fn member_margin_below_floor_warns_against_the_member_floor() {
        let warns = [TimedWarning::MarginBelowFloor {
            ordinal: Ordinal(1),
        }];
        // A member floor below the options floor: a margin of 1 ms meets it.
        let low = [(Ordinal(1), Margin::new(0.0, Duration::from_millis(1)))];
        let (plans, warnings) = plan_with(&[signal(None, Some(1_000_000))], &low).unwrap();
        assert_eq!(margin(plans[0].1), Micros(1_000));
        assert!(warnings.is_empty(), "{warnings:?}");
        // A member floor above the options floor, capped at half of max: a
        // margin of 15 ms is above 10 ms and below the 20 ms of the member.
        let high = [(Ordinal(1), Margin::new(0.0, Duration::from_millis(20)))];
        let (plans, warnings) = plan_with(&[signal(None, Some(30_000))], &high).unwrap();
        assert_eq!(margin(plans[0].1), Micros(15_000));
        assert_eq!(warnings, warns);
    }

    struct Probe;
    struct ProbeA;
    static CAT: ridl_rt::contract::CatalogRef = ridl_rt::contract::CatalogRef {
        name: "plan-test",
        hash: ridl_rt::contract::CatalogHash([0; 32]),
    };
    const PROBE_A: Member = Member {
        ordinal: Ordinal(1),
        kind: Kind::Signal,
        name: "a",
        timing: Some(Timing {
            mode: TimingMode::Range,
            min: None,
            max: Some(Us(1_000_000)),
        }),
        payloads: &[],
        streams: &[],
    };
    const PROBE_B: Member = Member {
        ordinal: Ordinal(2),
        name: "b",
        ..PROBE_A
    };
    struct ProbeB;
    impl ridl_rt::contract::Interface for Probe {
        const CATALOG: &'static ridl_rt::contract::CatalogRef = &CAT;
        const NUMBER: ridl_rt::contract::InterfaceNo = ridl_rt::contract::InterfaceNo(1);
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "Probe";
        const MEMBERS: &'static [Member] = &[PROBE_A, PROBE_B];
    }
    impl ridl_rt::contract::Interaction for ProbeA {
        type Iface = Probe;
        const MEMBER: &'static Member = &PROBE_A;
        const ROW: usize = 0;
    }
    impl ridl_rt::contract::Interaction for ProbeB {
        type Iface = Probe;
        const MEMBER: &'static Member = &PROBE_B;
        const ROW: usize = 1;
    }

    #[test]
    fn margin_floor_applies_between_20_and_100ms() {
        let (plan, warnings) =
            plan_of(signal(None, Some(50_000)), &TimingOptions::default()).unwrap();
        assert_eq!(margin(plan), Micros(10_000));
        assert!(warnings.is_empty());
    }

    #[test]
    fn margin_floor_capped_at_half_max() {
        let (plan, warnings) =
            plan_of(signal(None, Some(8_000)), &TimingOptions::default()).unwrap();
        assert_eq!(margin(plan), Micros(4_000));
        assert_eq!(
            warnings,
            [TimedWarning::MarginBelowFloor {
                ordinal: Ordinal(1)
            }]
        );
    }

    #[test]
    fn refresh_unmeetable_errors() {
        let opts = TimingOptions::default().margin_ratio(0.9995);
        assert_eq!(
            plan_of(signal(None, Some(1_000_000)), &opts),
            Err(TimedError::RefreshUnmeetable {
                ordinal: Ordinal(1)
            })
        );
    }

    #[test]
    fn min_beyond_refresh_warns() {
        let opts = TimingOptions::default();
        let (_, warnings) = plan_of(signal(Some(950_000), Some(1_000_000)), &opts).unwrap();
        assert_eq!(
            warnings,
            [TimedWarning::MinBeyondRefresh {
                ordinal: Ordinal(1)
            }]
        );
        let (_, warnings) = plan_of(signal(Some(1_000_000), Some(1_000_000)), &opts).unwrap();
        assert_eq!(
            warnings,
            [TimedWarning::MinBeyondRefresh {
                ordinal: Ordinal(1)
            }]
        );
    }

    /// A refresh exactly as long as `min` is met, so it does not warn.
    #[test]
    fn min_equal_to_refresh_does_not_warn() {
        let opts = TimingOptions::default();
        let (_, warnings) = plan_of(signal(Some(900_000), Some(1_000_000)), &opts).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    /// A refresh of exactly 1 ms is meetable; one microsecond less is not.
    #[test]
    fn refresh_of_exactly_1ms_is_meetable() {
        let opts = TimingOptions::default()
            .margin_ratio(0.0)
            .margin_floor(Duration::ZERO);
        assert!(plan_of(signal(None, Some(1_000)), &opts).is_ok());
        assert_eq!(
            plan_of(signal(None, Some(999)), &opts),
            Err(TimedError::RefreshUnmeetable {
                ordinal: Ordinal(1)
            })
        );
    }

    /// The 1 ms bound on the refresh is for signals: an event has no refresh,
    /// so an event with a tiny `max` is accepted.
    #[test]
    fn event_with_a_tiny_max_is_accepted() {
        let m = member(Kind::Event, TimingMode::Range, None, Some(1_000));
        let (plan, _) = plan_of(m, &TimingOptions::default()).unwrap();
        assert!(matches!(plan, MemberPlan::Event { .. }));
    }

    #[test]
    fn strict_below_1ms_errors() {
        let m = member(
            Kind::Signal,
            TimingMode::StrictPeriodic,
            Some(500),
            Some(500),
        );
        assert_eq!(
            plan_of(m, &TimingOptions::default()),
            Err(TimedError::PeriodTooShort {
                ordinal: Ordinal(1)
            })
        );
    }

    #[test]
    fn strict_has_no_margin_check() {
        let m = member(
            Kind::Signal,
            TimingMode::StrictPeriodic,
            Some(10_000),
            Some(10_000),
        );
        let (plan, warnings) = plan_of(m, &TimingOptions::default()).unwrap();
        assert_eq!(
            plan,
            MemberPlan::Strict {
                period: Micros(10_000)
            }
        );
        assert!(warnings.is_empty());
    }

    #[test]
    fn untimed_kinds_and_events_map_as_specified() {
        let opts = TimingOptions::default();
        for kind in [Kind::Command, Kind::Query, Kind::Fixed] {
            let m = member(kind, TimingMode::Range, None, Some(1_000_000));
            assert_eq!(plan_of(m, &opts).unwrap().0, MemberPlan::Untimed);
        }
        let m = member(Kind::Event, TimingMode::Range, Some(50_000), Some(500_000));
        assert_eq!(
            plan_of(m, &opts).unwrap().0,
            MemberPlan::Event {
                min: Some(Micros(50_000)),
                ttl: Some(Micros(500_000)),
                margin: Micros(50_000),
                floor: Micros(10_000),
            }
        );
    }

    #[test]
    fn option_defaults_and_builders() {
        let d = TimingOptions::default();
        assert_eq!(d.margin_floor, Micros(10_000));
        assert_eq!(d.max_queue, 64);
        assert_eq!(d.drain_limit, Micros(5_000_000));
        let o = d
            .margin_ratio(0.2)
            .margin_floor(Duration::from_millis(2))
            .max_queue(8)
            .drain_limit(Duration::from_secs(1));
        assert_eq!(o.margin_ratio, 0.2);
        assert_eq!(o.margin_floor, Micros(2_000));
        assert_eq!(o.max_queue, 8);
        assert_eq!(o.drain_limit, Micros(1_000_000));
    }

    #[test]
    fn max_queue_of_zero_is_one() {
        assert_eq!(TimingOptions::default().max_queue(0).max_queue, 1);
    }
}
