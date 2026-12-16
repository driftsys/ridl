//! Freshness on read: a runtime that holds a member's timing with a `max`
//! reports `Fresh` or `Stale` for a published signal. One that holds no timing,
//! a timing with no `max`, or a signal nothing has published reports
//! `Unbounded`.

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, NestedInstance, Ordinal, Timing,
    TimingMode, Tolerance,
};
use ridl_rt::port::{CoherentSignals, RawSample, SignalReader, SignalWriter};
use ridl_rt::sample::{Duration, Freshness};

const CAT: CatalogRef = CatalogRef {
    name: "freshness-test",
    hash: CatalogHash([7; 32]),
};

const NO: InterfaceNo = InterfaceNo(3);
/// A second interface number, for tests that tell two interfaces apart.
const OTHER_NO: InterfaceNo = InterfaceNo(4);
/// `signal strict @10ms`
const STRICT: Ordinal = Ordinal(1);
/// `signal range @[..500ms]`
const RANGE: Ordinal = Ordinal(2);
/// `signal open @[20ms..]`: a rate floor and no `max`
const OPEN: Ordinal = Ordinal(3);

struct Timed;

const fn signal(ordinal: Ordinal, timing: Timing) -> Member {
    Member {
        ordinal,
        kind: Kind::Signal,
        name: "s",
        timing: Some(timing),
        payloads: &[],
        streams: &[],
    }
}

impl Interface for Timed {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Timed";
    const MEMBERS: &'static [Member] = &[
        signal(
            STRICT,
            Timing {
                mode: TimingMode::StrictPeriodic,
                min: Some(Duration(10_000)),
                max: Some(Duration(10_000)),
            },
        ),
        signal(
            RANGE,
            Timing {
                mode: TimingMode::Range,
                min: None,
                max: Some(Duration(500_000)),
            },
        ),
        signal(
            OPEN,
            Timing {
                mode: TimingMode::Range,
                min: Some(Duration(20_000)),
                max: None,
            },
        ),
    ];
}

/// The same number as `Timed` has, with another member table: only `RANGE`,
/// bounded by 1 ms.
struct SameNumber;

impl Interface for SameNumber {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "SameNumber";
    const MEMBERS: &'static [Member] = &[signal(
        RANGE,
        Timing {
            mode: TimingMode::Range,
            min: None,
            max: Some(Duration(1_000)),
        },
    )];
}

/// A different interface number, with `STRICT` as an unbounded-by-timing
/// member: it has no timing at all.
struct Untimed;

impl Interface for Untimed {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OTHER_NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Untimed";
    const MEMBERS: &'static [Member] = &[Member {
        ordinal: STRICT,
        kind: Kind::Signal,
        name: "u",
        timing: None,
        payloads: &[],
        streams: &[],
    }];
}

/// The number of the one instance of `Outer`'s nested member.
const INSTANCE_NO: InterfaceNo = InterfaceNo(7);

/// The members of the nested interface: one signal bounded by 500 ms.
const INSTANCE_MEMBERS: &[Member] = &[signal(
    STRICT,
    Timing {
        mode: TimingMode::Range,
        min: None,
        max: Some(Duration(500_000)),
    },
)];

/// An interface with no member of its own and one nested instance.
struct Outer;

impl Interface for Outer {
    const CATALOG: &'static CatalogRef = &CAT;
    const NUMBER: InterfaceNo = OTHER_NO;
    const PROVISIONAL: bool = false;
    const NAME: &'static str = "Outer";
    const MEMBERS: &'static [Member] = &[];
    const NESTED: &'static [NestedInstance] = &[NestedInstance::new(
        INSTANCE_NO,
        "Outer.slots.0",
        INSTANCE_MEMBERS,
    )];
}

/// A runtime that applies no tolerance, so each test measures the staleness
/// bound of the contract alone.
fn exact_loopback() -> Loopback {
    let rt = Loopback::new(CAT);
    rt.set_tolerance(Tolerance::EXACT);
    rt
}

fn publish_on(rt: &mut Loopback, no: InterfaceNo, ord: Ordinal) {
    rt.set(no, ord, &[1]).expect("set");
    rt.commit();
}

fn publish(rt: &mut Loopback, ord: Ordinal) {
    publish_on(rt, NO, ord);
}

fn read_on(rt: &Loopback, no: InterfaceNo, ord: Ordinal) -> RawSample {
    let mut out = [0u8; 8];
    rt.read(no, ord, &mut out).expect("read")
}

fn read(rt: &Loopback, ord: Ordinal) -> RawSample {
    read_on(rt, NO, ord)
}

#[test]
fn registered_strict_signal_is_fresh_until_two_periods() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    publish(&mut rt, STRICT);
    rt.advance(Duration(20_000));
    assert_eq!(read(&rt, STRICT).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, STRICT).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn register_records_the_timings_of_each_instance() {
    let mut rt = exact_loopback();
    rt.register::<Outer>();
    publish_on(&mut rt, INSTANCE_NO, STRICT);
    rt.advance(Duration(500_000));
    assert_eq!(
        read_on(&rt, INSTANCE_NO, STRICT).freshness,
        Freshness::Fresh
    );
    rt.advance(Duration(1));
    assert_eq!(
        read_on(&rt, INSTANCE_NO, STRICT).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn registering_again_replaces_the_timings_of_each_instance() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    // `Holder`'s one instance has `Timed`'s number, 3, so registering
    // `Holder` replaces every timing `Timed` recorded under number 3.
    struct Holder;
    impl Interface for Holder {
        const CATALOG: &'static CatalogRef = &CAT;
        const NUMBER: InterfaceNo = InterfaceNo(9);
        const PROVISIONAL: bool = false;
        const NAME: &'static str = "Holder";
        const MEMBERS: &'static [Member] = &[];
        const NESTED: &'static [NestedInstance] =
            &[NestedInstance::new(NO, "Holder.slots.0", INSTANCE_MEMBERS)];
    }
    rt.register::<Holder>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(1_000_000));
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Unbounded,
        "the instance's entries replaced every entry under its number"
    );
}

#[test]
fn registered_range_signal_is_stale_past_max() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(500_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Fresh);
    rt.advance(Duration(1));
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn unregistered_member_stays_unbounded() {
    let mut rt = exact_loopback();
    publish(&mut rt, RANGE);
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Unbounded);
}

#[test]
fn a_timing_with_no_max_stays_unbounded() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    publish(&mut rt, OPEN);
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, OPEN).freshness, Freshness::Unbounded);
}

#[test]
fn an_unpublished_channel_stays_unbounded() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Unbounded);
}

#[test]
fn registering_again_replaces_the_timings() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    rt.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(500_001));
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn registering_a_second_type_with_the_same_number_replaces_the_first() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    rt.register::<SameNumber>();
    publish(&mut rt, STRICT);
    publish(&mut rt, RANGE);
    rt.advance(Duration(900_000));
    // STRICT has no entry any more, and RANGE has the bound of the second type.
    assert_eq!(read(&rt, STRICT).freshness, Freshness::Unbounded);
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Stale {
            by: Duration(899_000)
        }
    );
}

#[test]
fn registering_one_interface_leaves_another_interface_number_alone() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    rt.register::<Untimed>();
    publish(&mut rt, STRICT);
    publish_on(&mut rt, OTHER_NO, STRICT);
    rt.advance(Duration(20_001));
    assert_eq!(
        read(&rt, STRICT).freshness,
        Freshness::Stale { by: Duration(1) }
    );
    assert_eq!(
        read_on(&rt, OTHER_NO, STRICT).freshness,
        Freshness::Unbounded
    );
}

#[test]
fn registering_through_one_aggregate_reaches_another_on_the_same_store() {
    let mut rt = exact_loopback();
    let other = rt.attach();
    other.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(500_001));
    assert_eq!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { by: Duration(1) }
    );
}

#[test]
fn touch_refreshes_freshness() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    publish(&mut rt, RANGE);
    rt.advance(Duration(600_000));
    assert!(matches!(
        read(&rt, RANGE).freshness,
        Freshness::Stale { .. }
    ));
    rt.touch(NO, RANGE).expect("touch");
    rt.commit();
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Fresh);
}

#[test]
fn read_coherent_fills_freshness() {
    let mut rt = exact_loopback();
    rt.register::<Timed>();
    publish(&mut rt, STRICT);
    publish(&mut rt, RANGE);
    rt.advance(Duration(20_001));
    let mut out = [0u8; 8];
    let sentinel = RawSample {
        freshness: Freshness::Unbounded,
        ..read(&rt, STRICT)
    };
    let mut samples = [sentinel; 2];
    rt.read_coherent(NO, &[STRICT, RANGE], &mut out, &mut samples)
        .expect("read_coherent");
    assert_eq!(samples[0].freshness, Freshness::Stale { by: Duration(1) });
    assert_eq!(samples[1].freshness, Freshness::Fresh);
}

#[test]
fn read_coherent_applies_the_tolerance_of_each_signal() {
    let floor = |us| {
        Tolerance::EXACT
            .allowance_floor(Duration(us))
            .expect("valid floor")
    };
    // The default is EXACT; the interface has 5 ms and the range signal 100 ms.
    let mut rt = exact_loopback();
    rt.register_with::<Timed>(floor(5_000));
    rt.set_signal_tolerance_at(NO, RANGE, floor(100_000));
    publish(&mut rt, STRICT);
    publish(&mut rt, RANGE);
    let mut out = [0u8; 8];
    let sentinel = RawSample {
        freshness: Freshness::Unbounded,
        ..read(&rt, STRICT)
    };
    let mut samples = [sentinel; 2];
    let mut coherent = |rt: &Loopback| {
        rt.read_coherent(NO, &[STRICT, RANGE], &mut out, &mut samples)
            .expect("read_coherent");
        [samples[0].freshness, samples[1].freshness]
    };
    // The strict bound is 20 ms plus 5 ms, the range bound 500 ms plus 100 ms.
    rt.advance(Duration(25_000));
    assert_eq!(coherent(&rt), [Freshness::Fresh, Freshness::Fresh]);
    rt.advance(Duration(1));
    assert_eq!(
        coherent(&rt),
        [Freshness::Stale { by: Duration(1) }, Freshness::Fresh]
    );
    rt.advance(Duration(574_999));
    assert_eq!(
        coherent(&rt),
        [
            Freshness::Stale {
                by: Duration(575_000)
            },
            Freshness::Fresh
        ]
    );
    rt.advance(Duration(1));
    assert_eq!(
        coherent(&rt),
        [
            Freshness::Stale {
                by: Duration(575_001)
            },
            Freshness::Stale { by: Duration(1) }
        ]
    );
}
