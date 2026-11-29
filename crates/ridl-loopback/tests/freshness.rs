//! Freshness on read: a runtime that holds a member's timing with a `max`
//! reports `Fresh` or `Stale` for a published signal. One that holds no timing,
//! a timing with no `max`, or a signal nothing has published reports
//! `Unbounded`.

use ridl_loopback::Loopback;
use ridl_rt::contract::{
    CatalogHash, CatalogRef, Interface, InterfaceNo, Kind, Member, Ordinal, Timing, TimingMode,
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
/// `signal strict @10ms`, with a rate floor of 5 ms below the period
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
                min: Some(Duration(5_000)),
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
    let mut rt = Loopback::new(CAT);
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
fn registered_range_signal_is_stale_past_max() {
    let mut rt = Loopback::new(CAT);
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
    let mut rt = Loopback::new(CAT);
    publish(&mut rt, RANGE);
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Unbounded);
}

#[test]
fn a_timing_with_no_max_stays_unbounded() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    publish(&mut rt, OPEN);
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, OPEN).freshness, Freshness::Unbounded);
}

#[test]
fn an_unpublished_channel_stays_unbounded() {
    let mut rt = Loopback::new(CAT);
    rt.register::<Timed>();
    rt.advance(Duration(900_000));
    assert_eq!(read(&rt, RANGE).freshness, Freshness::Unbounded);
}

#[test]
fn registering_again_replaces_the_timings() {
    let mut rt = Loopback::new(CAT);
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
    let mut rt = Loopback::new(CAT);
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
    let mut rt = Loopback::new(CAT);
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
    let mut rt = Loopback::new(CAT);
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
    let mut rt = Loopback::new(CAT);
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
    let mut rt = Loopback::new(CAT);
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
